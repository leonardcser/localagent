import { goto } from "$app/navigation";
import { ApiError, reportError } from "#lib/api/client.ts";
import {
  deleteImageResult,
  deleteImageJob,
  editImage,
  type GenerateParams,
  generateImage,
  imageModels,
  imageResultUrl,
  listImageJobs,
  imageSourceUrl,
  unloadImageModel,
  upscaleImage,
} from "#lib/api/images.ts";
import type { ImageJob, ImageJobType, ImageModels } from "#lib/api/types.ts";
import { galleryDays, isRunning } from "#lib/domain/images.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";
import { undoable } from "./undo.ts";

const POLL_MS = 1500;

/** A source image for an edit or upscale, with a preview URL. */
export interface SourceImage {
  blob: Blob;
  url: string;
}

/** What the composer submits next. Kept across page visits. */
class Draft {
  mode = $state<ImageJobType>("generate");
  /** The chosen model per mode. */
  model = $state<Record<ImageJobType, string>>({
    generate: "",
    edit: "",
    upscale: "",
  });
  prompt = $state("");
  negativePrompt = $state("");
  width = $state(1024);
  height = $state(1024);
  /** Blank means the model's default. */
  steps = $state("");
  seed = $state("");
  guidance = $state("");
  count = $state(1);
  scale = $state(0);
  sources = $state<SourceImage[]>([]);

  addSources(blobs: Blob[]) {
    const added = blobs
      .filter((b) => b.type.startsWith("image/"))
      .map((blob) => ({ blob, url: URL.createObjectURL(blob) }));
    this.sources = [...this.sources, ...added];
    return added.length;
  }

  removeSource(i: number) {
    URL.revokeObjectURL(this.sources[i].url);
    this.sources = this.sources.filter((_, j) => j !== i);
  }

  clearSources() {
    for (const s of this.sources) URL.revokeObjectURL(s.url);
    this.sources = [];
  }
}

const optionalInt = (v: string) => {
  const n = Number.parseInt(v, 10);
  return Number.isFinite(n) ? n : undefined;
};

const optionalFloat = (v: string) => {
  const n = Number.parseFloat(v);
  return Number.isFinite(n) && n > 0 ? n : undefined;
};

async function fetchBlob(url: string): Promise<Blob> {
  const res = await fetch(url);
  if (!res.ok) throw new ApiError(res.status, `Couldn't load the image`);
  return res.blob();
}

/** Image jobs, the image service's models and the composer draft. */
class Images {
  models = $state<ImageModels | null>(null);
  /** Why the models could not be loaded (the service is down). */
  serviceError = $state("");
  jobs = $state<ImageJob[]>([]);
  loaded = $state(false);
  submitting = $state(false);
  draft = new Draft();
  /** Bumped to ask the composer to take focus. */
  focusRequest = $state(0);
  /** Set by the Images page while it is mounted. */
  viewing = false;

  /** Server indices of images waiting for their Undo toast, per job. */
  private hidden = $state<Record<string, number[]>>({});
  /** Bumped when a job's images shift, so cached URLs are not reused. */
  private revs = $state<Record<string, number>>({});
  private timer: ReturnType<typeof setTimeout> | undefined;
  private loading: Promise<void> | null = null;

  days = $derived(
    galleryDays(this.jobs, (id, i) => this.hidden[id]?.includes(i) ?? false),
  );

  /** Finished images in gallery order, for lightbox navigation. */
  images = $derived(
    this.days.flatMap((d) => d.items.filter((i) => i.kind === "image")),
  );

  running = $derived(this.jobs.filter(isRunning).length);

  url(job: string, index: number): string {
    const rev = this.revs[job];
    return rev
      ? `${imageResultUrl(job, index)}?r=${rev}`
      : imageResultUrl(job, index);
  }

  /** Loads jobs and models once; later calls refresh in the background. */
  load(): Promise<void> {
    if (this.loaded) {
      void this.fetchJobs();
      if (!this.models) void this.fetchModels();
      return Promise.resolve();
    }
    this.loading ??= Promise.all([this.fetchJobs(), this.fetchModels()]).then(
      () => {},
    );
    return this.loading;
  }

  async fetchModels() {
    try {
      const models = await imageModels();
      this.models = models;
      this.serviceError = "";
      for (const mode of ["generate", "edit", "upscale"] as const)
        if (!models[mode].includes(this.draft.model[mode]))
          this.draft.model[mode] = models[mode][0] ?? "";
    } catch (err) {
      this.serviceError =
        err instanceof Error ? err.message : "Image service unavailable";
    }
  }

  private async fetchJobs() {
    try {
      const before = new Map(this.jobs.map((j) => [j.id, j.status]));
      this.jobs = await listImageJobs();
      this.loaded = true;
      this.announce(before);
      this.schedulePoll();
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load images", () => this.load());
    }
  }

  /** Reports jobs that finished since the last poll. */
  private announce(before: Map<string, string>) {
    let finished = false;
    for (const job of this.jobs) {
      const was = before.get(job.id);
      if (!was || !["pending", "generating"].includes(was) || isRunning(job))
        continue;
      finished = true;
      if (job.status === "error")
        toasts.error("Image failed", { detail: job.error ?? "Unknown error" });
      else if (!this.viewing)
        toasts.show(job.image_count > 1 ? "Images ready" : "Image ready", {
          action: { label: "View", run: () => void goto("/images") },
        });
    }
    // The service loads models on demand; show which one is now in memory.
    if (finished) void this.fetchModels();
  }

  private schedulePoll() {
    clearTimeout(this.timer);
    if (this.running > 0)
      this.timer = setTimeout(() => this.fetchJobs(), POLL_MS);
  }

  private queued(id: string, job: Omit<ImageJob, "id">) {
    this.jobs = [...this.jobs, { ...job, id }];
    this.schedulePoll();
  }

  private placeholder(
    type: ImageJobType,
    fields: Partial<ImageJob>,
  ): Omit<ImageJob, "id"> {
    return {
      type,
      model: this.draft.model[type],
      prompt: "",
      width: 0,
      height: 0,
      count: 1,
      status: "pending",
      image_count: 0,
      created_at: new Date().toISOString(),
      ...fields,
    };
  }

  /** Submits the draft. Returns true when the job was queued. */
  async submit(): Promise<boolean> {
    const d = this.draft;
    const model = d.model[d.mode];
    const prompt = d.prompt.trim();
    if (!model || this.submitting) return false;
    if (d.mode !== "upscale" && !prompt) return false;
    if (d.mode !== "generate" && d.sources.length === 0) return false;

    const params: GenerateParams = {
      model,
      prompt,
      negative_prompt: d.negativePrompt.trim() || undefined,
      seed: optionalInt(d.seed),
      steps: optionalInt(d.steps),
      guidance_scale: optionalFloat(d.guidance),
      count: d.count,
    };
    const blobs = d.sources.map((s) => s.blob);
    this.submitting = true;
    try {
      if (d.mode === "generate") {
        const id = await generateImage({
          ...params,
          width: d.width,
          height: d.height,
        });
        this.queued(
          id,
          this.placeholder("generate", {
            ...params,
            width: d.width,
            height: d.height,
          }),
        );
      } else if (d.mode === "edit") {
        const id = await editImage(blobs, params);
        this.queued(
          id,
          this.placeholder("edit", { ...params, source_images: blobs.length }),
        );
      } else {
        const id = await upscaleImage(blobs, {
          model,
          scale: d.scale || undefined,
        });
        this.queued(
          id,
          this.placeholder("upscale", {
            count: blobs.length,
            source_images: blobs.length,
          }),
        );
      }
      return true;
    } catch (err) {
      reportError(err, "Couldn't queue the image", () => this.submit());
      return false;
    } finally {
      this.submitting = false;
    }
  }

  /** Upscales one finished image right away with `model`. */
  async upscale(job: string, index: number, model: string) {
    try {
      const blob = await fetchBlob(this.url(job, index));
      const id = await upscaleImage([blob], { model });
      this.queued(
        id,
        this.placeholder("upscale", { model, count: 1, source_images: 1 }),
      );
      toasts.show("Upscale queued");
    } catch (err) {
      reportError(err, "Couldn't upscale the image");
    }
  }

  /** Loads a finished image into the composer as the image to edit. */
  async editFrom(job: string, index: number) {
    try {
      const blob = await fetchBlob(this.url(job, index));
      this.draft.clearSources();
      this.draft.addSources([blob]);
      this.draft.mode = "edit";
      this.draft.prompt = "";
      this.focusRequest++;
    } catch (err) {
      reportError(err, "Couldn't load the image");
    }
  }

  /** Copies a job's settings (and its source images) into the composer. */
  async reuse(job: ImageJob) {
    const d = this.draft;
    d.mode = job.type;
    if (this.models?.[job.type].includes(job.model))
      d.model[job.type] = job.model;
    d.prompt = job.prompt;
    d.negativePrompt = job.negative_prompt ?? "";
    d.steps = job.steps ? String(job.steps) : "";
    d.seed = job.seed !== undefined ? String(job.seed) : "";
    d.guidance = job.guidance_scale ? String(job.guidance_scale) : "";
    d.scale = job.scale ?? 0;
    if (job.type !== "upscale") d.count = job.count;
    if (job.type === "generate" && job.width && job.height) {
      d.width = job.width;
      d.height = job.height;
    }
    d.clearSources();
    this.focusRequest++;
    if (!job.source_images) return;
    try {
      const blobs = await Promise.all(
        Array.from({ length: job.source_images }, (_, i) =>
          fetchBlob(imageSourceUrl(job.id, i)),
        ),
      );
      d.addSources(blobs);
    } catch (err) {
      reportError(err, "Couldn't load the source images");
    }
  }

  /** Resubmits a failed job with the same settings. */
  async retry(job: ImageJob) {
    await this.reuse(job);
    if (await this.submit()) void this.dismiss(job.id);
  }

  /** Removes a job (cancels it when it is still queued). */
  async dismiss(id: string) {
    const before = this.jobs;
    this.jobs = this.jobs.filter((j) => j.id !== id);
    try {
      await deleteImageJob(id);
    } catch (err) {
      if (err instanceof ApiError && err.status === 404) return;
      this.jobs = before;
      reportError(err, "Couldn't remove the job");
    }
  }

  /** Hides one image at once; it is deleted unless Undo is used. */
  removeImage(job: string, index: number) {
    const entry = { job, index };
    this.setHidden(entry, true);
    undoable(
      "Image deleted",
      (keepalive) => this.commitRemoval(entry, keepalive),
      () => this.setHidden(entry, false),
    );
  }

  /** The last delete sent. Each shifts the images after it, so the next one
   * waits for it to know its index. */
  private lastRemoval: Promise<unknown> = Promise.resolve();

  private commitRemoval(
    entry: { job: string; index: number },
    keepalive: boolean,
  ) {
    const send = async () => {
      try {
        const remaining = await deleteImageResult(
          entry.job,
          entry.index,
          keepalive,
        );
        this.committed(entry, remaining);
      } catch (err) {
        if (err instanceof ApiError && err.status === 404) {
          this.setHidden(entry, false);
          void this.fetchJobs();
          return;
        }
        reportError(err, "Couldn't delete the image");
        throw err;
      }
    };
    const sent = this.lastRemoval.then(send, send);
    this.lastRemoval = sent;
    return sent;
  }

  private pendingEntries: { job: string; index: number }[] = [];

  private setHidden(entry: { job: string; index: number }, on: boolean) {
    if (on) this.pendingEntries.push(entry);
    else this.pendingEntries = this.pendingEntries.filter((e) => e !== entry);
    this.syncHidden();
  }

  private syncHidden() {
    const next: Record<string, number[]> = {};
    for (const e of this.pendingEntries) (next[e.job] ??= []).push(e.index);
    this.hidden = next;
  }

  /** The server shifted later images down by one: follow it locally. */
  private committed(entry: { job: string; index: number }, remaining: number) {
    this.pendingEntries = this.pendingEntries.filter((e) => e !== entry);
    for (const e of this.pendingEntries)
      if (e.job === entry.job && e.index > entry.index) e.index--;
    this.syncHidden();
    this.revs = { ...this.revs, [entry.job]: (this.revs[entry.job] ?? 0) + 1 };
    this.jobs =
      remaining === 0
        ? this.jobs.filter((j) => j.id !== entry.job)
        : this.jobs.map((j) =>
            j.id === entry.job ? { ...j, image_count: remaining } : j,
          );
  }

  async unload() {
    try {
      await unloadImageModel();
      toasts.show("Model unloaded");
    } catch (err) {
      reportError(err, "Couldn't unload the model");
    }
    await this.fetchModels();
  }
}

export const images = new Images();
