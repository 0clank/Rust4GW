// The wiki sorts its pictures into folders by the MD5 of their name, and browsers have no MD5.

/** The first two digits are all that is needed. https://www.rfc-editor.org/rfc/rfc1321 */
export function md5(text: string): string {
  const bytes = new TextEncoder().encode(text);
  const words = new Uint32Array((((bytes.length + 8) >> 6) + 1) * 16);
  bytes.forEach((byte, at) => (words[at >> 2]! |= byte << ((at % 4) * 8)));
  words[bytes.length >> 2]! |= 0x80 << ((bytes.length % 4) * 8);
  words[words.length - 2] = bytes.length * 8;
  const turns = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];
  const state = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
  for (let block = 0; block < words.length; block += 16) {
    let [a, b, c, d] = state as [number, number, number, number];
    for (let step = 0; step < 64; step++) {
      const round = step >> 4;
      const mixed = [(b & c) | (~b & d), (d & b) | (~d & c), b ^ c ^ d, c ^ (b | ~d)][round]!;
      const place = [step, 5 * step + 1, 3 * step + 5, 7 * step][round]! % 16;
      const sine = Math.floor(Math.abs(Math.sin(step + 1)) * 2 ** 32);
      const sum = (a + mixed + sine + words[block + place]!) | 0;
      const turn = turns[round * 4 + (step % 4)]!;
      [a, d, c, b] = [d, c, b, (b + ((sum << turn) | (sum >>> (32 - turn)))) | 0];
    }
    [a, b, c, d].forEach((it, at) => (state[at] = (state[at]! + it) | 0));
  }
  const digits = state.flatMap((word) => [0, 8, 16, 24].map((shift) => (word >>> shift) & 0xff));
  return digits.map((byte) => byte.toString(16).padStart(2, "0")).join("");
}
