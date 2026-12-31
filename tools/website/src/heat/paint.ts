// The colors of a heatmap, and its picture that lies on the ground of a map, from above and in 3D. Where there is nothing, it is transparent.

import type { Paint } from "../cinema/theatre";
import { shareOf, type Heat, type What } from "./heat";

type Color = readonly [red: number, green: number, blue: number];

/** One hue for each, from dark to light, because the ground is dark. */
export const RAMPS: Record<What, readonly Color[]> = {
  deaths: [[122, 24, 48], [214, 44, 62], [255, 122, 92], [255, 226, 200]],
  fights: [[20, 58, 130], [32, 118, 222], [104, 190, 255], [228, 245, 255]],
  loot: [[10, 84, 78], [16, 146, 124], [84, 214, 172], [222, 255, 238]],
};
/** Up to here it fades into the ground. */
const FADES = 0.3;
/** Pixels on the longer side. */
const LARGEST = 2_048;

/** `share` is from 0 to 1. The last one is how much it covers the ground. */
export function colorOf(what: What, share: number): readonly [...Color, number] {
  const ramp = RAMPS[what];
  const place = Math.min(1, Math.max(0, share)) * (ramp.length - 1);
  const at = Math.min(ramp.length - 2, Math.floor(place));
  const mixed = (i: 0 | 1 | 2) => Math.round(ramp[at]![i] + (ramp[at + 1]![i] - ramp[at]![i]) * (place - at));
  return [mixed(0), mixed(1), mixed(2), Math.min(1, share / FADES)];
}

/** For the explanation beside the map. */
export const gradientOf = (what: What) =>
  `linear-gradient(90deg, ${Array.from({ length: 13 }, (_, i) => `rgb(${colorOf(what, i / 12).slice(0, 3).join(" ")} / ${colorOf(what, i / 12)[3].toFixed(2)})`).join(", ")})`;

/** `ground` is what one can walk on, in the X and Y of the map. With it, nothing is painted beside it. */
export function paintOf(heat: Heat, what: What, ground?: Path2D): Paint {
  const { width, height, values, highest, area } = heat;
  const small = document.createElement("canvas");
  [small.width, small.height] = [width, height];
  const pen = small.getContext("2d")!;
  const image = pen.createImageData(width, height);
  values.forEach((value, i) => {
    const [red, green, blue, cover] = colorOf(what, shareOf(value, highest));
    image.data.set([red, green, blue, Math.round(cover * 255)], 4 * i);
  });
  pen.putImageData(image, 0, 0);
  // Each value stands in the middle of its pixel
  const [wide, high] = [(area.east - area.west) / (width - 1), (area.north - area.south) / (height - 1)];
  const outside = { west: area.west - wide / 2, east: area.east + wide / 2, south: area.south - high / 2, north: area.north + high / 2 };
  const scale = Math.max(1, Math.floor(LARGEST / Math.max(width, height)));
  const picture = document.createElement("canvas");
  [picture.width, picture.height] = [width * scale, height * scale];
  const large = picture.getContext("2d")!;
  large.imageSmoothingQuality = "high";
  large.drawImage(small, 0, 0, picture.width, picture.height);
  if (ground) {
    large.globalCompositeOperation = "destination-in";
    large.setTransform(scale / wide, 0, 0, -scale / high, (-outside.west * scale) / wide, (outside.north * scale) / high);
    large.fill(ground);
  }
  return { area: outside, picture, strength: 0.85 };
}
