export const number = (n: number) => n.toLocaleString("de-DE");
export const date = (seconds: number) => new Date(seconds * 1000).toLocaleDateString("de-DE", { dateStyle: "medium" });
export const playtime = (seconds: number) =>
  seconds < 3600 ? `${Math.ceil(seconds / 60)} Min.` : `${number(Math.floor(seconds / 3600))} Std. ${Math.floor((seconds % 3600) / 60)} Min.`;
