/** The text of a file the user picked: UTF-8 (with or without a BOM), else the Windows-1252 older programs write. */
export function decodeText(bytes: ArrayBuffer): { text: string; legacy: boolean } {
  try {
    return { text: new TextDecoder('utf-8', { fatal: true }).decode(bytes), legacy: false };
  } catch {
    return { text: new TextDecoder('windows-1252').decode(bytes), legacy: true };
  }
}

export const readText = async (file: Blob) => decodeText(await file.arrayBuffer()).text;
