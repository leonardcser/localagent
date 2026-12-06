// See https://svelte.dev/docs/kit/types#app.d.ts
// for information about these interfaces
declare global {
  namespace App {
    // interface Error {}
    // interface Locals {}
    // interface PageData {}
    interface PageState {
      /** The task open in the detail panel or sheet. */
      taskId?: string;
      /** The detail added the history entry, so closing goes back. */
      opened?: boolean;
    }
    // interface Platform {}
  }
}

export {};
