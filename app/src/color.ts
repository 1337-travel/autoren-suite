/** Screen color in printing ink, as a percentage. */
export const hex2cmyk = (h: string): number[] => { const [r, g, b] = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255); const k = 1 - Math.max(r, g, b); return k === 1 ? [0, 0, 0, 100] : [(1 - r - k) / (1 - k), (1 - g - k) / (1 - k), (1 - b - k) / (1 - k), k].map((x) => Math.round(x * 100)); };
