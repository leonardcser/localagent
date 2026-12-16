<script lang="ts">
import { type Snippet, untrack } from "svelte";
import { cn } from "./cn.ts";
import { provideFieldId } from "./field.ts";

let {
  label,
  id: given,
  hint,
  error,
  inline = false,
  class: className,
  children,
}: {
  label: string;
  /** The labelled element's id, for a native control outside the ui kit. */
  id?: string;
  /** Muted help under the control. */
  hint?: string;
  /** Replaces the hint while the value is invalid. */
  error?: string;
  /** Label on the left, control on the right. */
  inline?: boolean;
  class?: string;
  /** One control; Input, Select, Textarea and Stepper take the label's id. */
  children: Snippet;
} = $props();

const uid = $props.id();
const id = untrack(() => given) ?? uid;
provideFieldId(id);
</script>

<!-- A labelled control in a form: the label above it, or beside it inline. -->
<div class={cn("flex flex-col gap-1.5", className)}>
  <div class={inline ? "flex min-h-ctl-md items-center justify-between gap-3" : "contents"}>
    <label for={id} class="text-sm font-medium text-fg-muted">{label}</label>
    {@render children()}
  </div>
  {#if error}
    <p class="text-sm text-danger" role="alert">{error}</p>
  {:else if hint}
    <p class="text-sm text-fg-subtle">{hint}</p>
  {/if}
</div>
