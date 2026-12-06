<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import CircleAlert from "@lucide/svelte/icons/circle-alert";
import ImagePlus from "@lucide/svelte/icons/image-plus";
import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
import X from "@lucide/svelte/icons/x";
import { presetFor, sizePresets } from "#lib/domain/images.ts";
import { images } from "#lib/stores/images.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import Popover from "#lib/ui/Popover.svelte";
import Textarea from "#lib/ui/Textarea.svelte";

let { dragging = false }: { dragging?: boolean } = $props();

const d = images.draft;
let textarea = $state<HTMLTextAreaElement>();
let fileInput = $state<HTMLInputElement>();

let models = $derived(images.models?.[d.mode] ?? []);
let preset = $derived(presetFor(d.width, d.height));
let advanced = $derived(
  !!(d.steps || d.seed || d.guidance || d.negativePrompt.trim()) ||
    (d.mode === "generate" && !preset),
);
let canSubmit = $derived(
  !!d.model[d.mode] &&
    !images.submitting &&
    (d.mode === "upscale" || d.prompt.trim().length > 0) &&
    (d.mode === "generate" || d.sources.length > 0),
);
const verbs = { generate: "Generate", edit: "Edit", upscale: "Upscale" };
const placeholders = {
  generate: "Describe an image",
  edit: "Describe the change",
  upscale: "",
};

$effect(() => {
  if (images.focusRequest) textarea?.focus();
});

/** Adds source images; a picture added while generating switches to Edit. */
export function addFiles(files: File[]) {
  if (d.addSources(files) === 0) return;
  if (d.mode === "generate" && images.models?.edit.length) d.mode = "edit";
}

async function submit() {
  if (!canSubmit) return;
  await images.submit();
}

function onkeydown(e: KeyboardEvent) {
  if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    void submit();
  } else if (e.key === "Escape") textarea?.blur();
}

function onpaste(e: ClipboardEvent) {
  const files = [...(e.clipboardData?.files ?? [])].filter((f) =>
    f.type.startsWith("image/"),
  );
  if (files.length) {
    e.preventDefault();
    addFiles(files);
  }
}

const fieldLabel = "text-sm font-medium text-fg-muted";
</script>

{#snippet modelLabel(name: string)}
  <span class="max-w-36 truncate touch:max-w-28">{name || "No model"}</span>
{/snippet}

<div class="px-gutter pt-1 pb-2">
  <div
    class="flex flex-col rounded-xl border bg-raised p-1 shadow-[0_1px_2px_oklch(0_0_0/0.06)] transition-[border-color,box-shadow] focus-within:border-accent/50 focus-within:shadow-[0_0_0_3px_var(--color-selected)] {dragging
      ? 'border-accent shadow-[0_0_0_3px_var(--color-selected)]'
      : 'border-border-strong'}"
  >
    {#if images.serviceError && !images.models}
      <div class="flex min-h-ctl-lg items-center gap-2 px-2 py-1 text-base text-fg-muted">
        <CircleAlert class="size-icon shrink-0 text-danger" strokeWidth={1.75} />
        <span class="min-w-0 flex-1">Image service unavailable. {images.serviceError}</span>
        <Button size="sm" onclick={() => images.fetchModels()}>Retry</Button>
      </div>
    {:else}
      {#if d.mode !== "generate"}
        <div class="flex flex-wrap items-center gap-1.5 p-1">
          {#each d.sources as source, i (source.url)}
            <div class="group relative size-14 overflow-hidden rounded-md bg-fill touch:size-16">
              <img src={source.url} alt="Source {i + 1}" class="size-full object-cover" />
              <button
                type="button"
                aria-label="Remove source {i + 1}"
                class="absolute top-0.5 right-0.5 flex size-5 items-center justify-center rounded-full bg-scrim text-white opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100 touch:opacity-100"
                onclick={() => d.removeSource(i)}
              >
                <X class="size-3" strokeWidth={2.5} />
              </button>
            </div>
          {/each}
          <button
            type="button"
            class="flex h-14 items-center gap-2 rounded-md border border-dashed border-border-strong px-3 text-sm text-fg-subtle transition-colors hover:bg-hover hover:text-fg-muted touch:h-16"
            onclick={() => fileInput?.click()}
          >
            <ImagePlus class="size-icon" strokeWidth={1.75} />
            {d.sources.length === 0
              ? `Add an image to ${d.mode === "edit" ? "edit" : "upscale"}: drop, paste or choose`
              : "Add"}
          </button>
        </div>
      {/if}

      {#if d.mode !== "upscale"}
        <Textarea
          bind:ref={textarea}
          bind:value={d.prompt}
          placeholder={placeholders[d.mode]}
          aria-label="Prompt"
          maxHeight={240}
          class="min-h-15 px-2 py-1.5"
          {onkeydown}
          {onpaste}
        />
      {/if}

      <!-- One row on desktop; on narrow screens the settings scroll and the
           action takes its own full-width row. -->
      <div class="flex flex-wrap items-center gap-1">
        <div class="flex min-w-0 items-center gap-1 max-md:w-full max-md:overflow-x-auto max-md:[scrollbar-width:none]">
          {#if d.mode === "generate"}
            <IconButton icon={ImagePlus} label="Edit an image" onclick={() => fileInput?.click()} />
          {/if}

          <Menu align="start">
            {#snippet trigger({ props })}
              <Button {...props} variant="ghost" class="px-2.5" aria-label="Model: {d.model[d.mode]}">
                {@render modelLabel(d.model[d.mode])}
                <ChevronDown class="size-3.5 text-fg-subtle" strokeWidth={2} />
              </Button>
            {/snippet}
            {#each models as m (m)}
              <MenuItem label={m} icon={m === d.model[d.mode] ? Check : undefined} onSelect={() => (d.model[d.mode] = m)} />
            {/each}
          </Menu>

          {#if d.mode === "generate"}
            <Menu align="start">
              {#snippet trigger({ props })}
                <Button {...props} variant="ghost" class="px-2.5" aria-label="Size">
                  <span class="tabular-nums">{preset ? preset.id : `${d.width}×${d.height}`}</span>
                  <ChevronDown class="size-3.5 text-fg-subtle" strokeWidth={2} />
                </Button>
              {/snippet}
              {#each sizePresets as p (p.id)}
                <MenuItem
                  label="{p.label} · {p.width}×{p.height}"
                  icon={p === preset ? Check : undefined}
                  onSelect={() => {
                    d.width = p.width;
                    d.height = p.height;
                  }}
                />
              {/each}
            </Menu>
          {/if}

          {#if d.mode === "upscale"}
            <Menu align="start">
              {#snippet trigger({ props })}
                <Button {...props} variant="ghost" class="px-2.5" aria-label="Scale">
                  {d.scale ? `${d.scale}×` : "Model scale"}
                  <ChevronDown class="size-3.5 text-fg-subtle" strokeWidth={2} />
                </Button>
              {/snippet}
              {#each [0, 2, 4] as s (s)}
                <MenuItem label={s ? `${s}×` : "Model scale"} icon={s === d.scale ? Check : undefined} onSelect={() => (d.scale = s)} />
              {/each}
            </Menu>
          {:else}
            <Menu align="start">
              {#snippet trigger({ props })}
                <Button {...props} variant="ghost" class="px-2.5" aria-label="Number of images">
                  <span class="tabular-nums">×{d.count}</span>
                  <ChevronDown class="size-3.5 text-fg-subtle" strokeWidth={2} />
                </Button>
              {/snippet}
              {#each [1, 2, 3, 4] as n (n)}
                <MenuItem label={n === 1 ? "1 image" : `${n} images`} icon={n === d.count ? Check : undefined} onSelect={() => (d.count = n)} />
              {/each}
            </Menu>

            <Popover align="start" class="w-72 p-3">
              {#snippet trigger({ props })}
                <IconButton {...props} icon={SlidersHorizontal} label="Options" pressed={advanced} />
              {/snippet}
              <div class="flex flex-col gap-3">
                {#if d.mode === "generate"}
                  <div class="flex flex-col gap-1.5">
                    <span class={fieldLabel}>Size</span>
                    <div class="flex items-center gap-2">
                      <Input
                        value={String(d.width)}
                        oninput={(e) => (d.width = Number(e.currentTarget.value) || 0)}
                        aria-label="Width"
                        inputmode="numeric"
                        class="w-full"
                      />
                      <span class="text-fg-subtle">×</span>
                      <Input
                        value={String(d.height)}
                        oninput={(e) => (d.height = Number(e.currentTarget.value) || 0)}
                        aria-label="Height"
                        inputmode="numeric"
                        class="w-full"
                      />
                    </div>
                  </div>
                {/if}
                <div class="grid grid-cols-3 gap-2">
                  <div class="flex flex-col gap-1.5">
                    <span class={fieldLabel}>Steps</span>
                    <Input bind:value={d.steps} aria-label="Steps" placeholder="Auto" inputmode="numeric" />
                  </div>
                  <div class="flex flex-col gap-1.5">
                    <span class={fieldLabel}>Guidance</span>
                    <Input bind:value={d.guidance} aria-label="Guidance" placeholder="Auto" inputmode="decimal" />
                  </div>
                  <div class="flex flex-col gap-1.5">
                    <span class={fieldLabel}>Seed</span>
                    <Input bind:value={d.seed} aria-label="Seed" placeholder="Random" inputmode="numeric" />
                  </div>
                </div>
                <div class="flex flex-col gap-1.5">
                  <span class={fieldLabel}>Negative prompt</span>
                  <Input bind:value={d.negativePrompt} aria-label="Negative prompt" placeholder="What to avoid" />
                </div>
              </div>
            </Popover>
          {/if}
        </div>

        <Button variant="primary" class="ml-auto max-md:w-full" disabled={!canSubmit} onclick={submit}>
          {verbs[d.mode]}
        </Button>
      </div>
    {/if}
  </div>
  <input
    bind:this={fileInput}
    type="file"
    accept="image/*"
    multiple
    hidden
    onchange={(e) => {
      const input = e.currentTarget;
      if (input.files) addFiles([...input.files]);
      input.value = "";
    }}
  />
</div>
