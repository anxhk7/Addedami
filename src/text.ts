/**
 * The text of a small file another program wrote, such as a disc's .cue
 * sheet or a .url shortcut, which carry no encoding of their own: UTF-16 or
 * UTF-8 when a byte order mark says so, else UTF-8 when the bytes are valid
 * UTF-8, else the Western Windows code page used by legacy shortcuts and sheets.
 */
export function decodeText(bytes: Uint8Array): string {
  if (bytes[0] === 0xff && bytes[1] === 0xfe) {
    return new TextDecoder('utf-16le').decode(bytes);
  }
  if (bytes[0] === 0xfe && bytes[1] === 0xff) {
    return new TextDecoder('utf-16be').decode(bytes);
  }
  try {
    // Fatal, so older text isn't misread; a UTF-8 mark is dropped.
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder('windows-1252').decode(bytes);
  }
}
