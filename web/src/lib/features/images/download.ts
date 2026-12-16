/** Saves an image URL as a file named after its job. */
export function download(url: string, job: string, index: number) {
  const a = document.createElement("a");
  a.href = url;
  a.download = `localagent-${job}-${index + 1}.png`;
  a.click();
}
