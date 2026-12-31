// The programs that draw the land and those on it. Everything is lit by one sun, whose shadows are drawn first. In a film only a circle
// around the middle of the picture is in the light, as on a stage. A map is light everywhere: `air`.

/** Where a point is in the picture, or for the shadows how the sun sees it. */
const PLACE = `
uniform vec3 eye, right, up, forward;
uniform vec4 lens; // width and height for a depth of 1, the nearest depth and the farthest
uniform vec3 sunAt, sunRight, sunUp, sun; // the middle of the shadows, and from where the light comes
uniform vec2 sunReach; // to the sides, and along the light
vec3 fromSun(vec3 at) {
  vec3 from = at - sunAt;
  return vec3(dot(from, sunRight) / sunReach.x, dot(from, sunUp) / sunReach.x, -dot(from, sun) / sunReach.y);
}
vec4 place(vec3 at, float nearer) {
#ifdef SHADOWS
  return vec4(fromSun(at), 1.0);
#else
  vec3 from = at - eye;
  float deep = dot(from, forward);
  float z = (deep * (lens.w + lens.z) - 2.0 * lens.w * lens.z) / (lens.w - lens.z);
  return vec4(dot(from, right) * lens.x, dot(from, up) * lens.y, z - nearer * deep, deep);
#endif
}`;

const LIGHT = `
precision highp float;
precision highp sampler2DShadow;
uniform vec3 eye, right, up, forward;
uniform vec4 lens;
uniform vec3 sunAt, sunRight, sunUp, sun;
uniform vec2 sunReach;
uniform sampler2DShadow shadows;
uniform vec3 sunColor, skyColor, bounce, fog;
uniform vec4 stage; // the middle of the picture, and how far it is in the light
uniform vec2 air; // what is around it: 0 the dark of a stage, 1 nothing, 2 a sky, and how far one can see there
out vec4 color;
float sunny(vec3 at, vec3 normal) {
  float texel = 1.0 / float(textureSize(shadows, 0).x);
  vec3 from = at + normal * max(5.0, sunReach.x * texel * 1.6) - sunAt;
  vec3 seen = vec3(dot(from, sunRight) / sunReach.x, dot(from, sunUp) / sunReach.x, -dot(from, sun) / sunReach.y) * 0.5 + 0.5;
  if (any(greaterThan(abs(seen - 0.5), vec3(0.499)))) return 1.0;
  float all = 0.0;
  for (int i = 0; i < 4; i++) all += texture(shadows, seen + vec3(float(i & 1) * 1.4 - 0.7, float(i >> 1) * 1.4 - 0.7, 0.0) * vec3(texel, texel, 0.0) - vec3(0.0, 0.0, 0.0012));
  // Where nobody knows the shadows any more, they do not end all at once
  vec2 edge = abs(seen.xy - 0.5);
  return mix(all * 0.25, 1.0, air.x < 0.5 ? 0.0 : smoothstep(0.4, 0.49, max(edge.x, edge.y)));
}
vec3 skyAt(vec3 way) {
  vec3 low = mix(skyColor, sunColor * 0.5, 0.45) * 1.25;
  vec3 all = mix(low, skyColor * vec3(0.55, 0.72, 1.05), pow(clamp(way.z, 0.0, 1.0), 0.6));
  float near = max(0.0, dot(way, sun));
  return all + sunColor * (smoothstep(0.9994, 0.9998, near) * 4.0 + pow(near, 160.0) * 0.35 + pow(near, 10.0) * 0.1);
}
vec3 lit(vec3 own, vec3 at, vec3 normal, float shine) {
  float straight = max(0.0, dot(normal, sun)) * sunny(at, normal);
  vec3 light = sunColor * straight + mix(bounce, skyColor, normal.z * 0.5 + 0.5);
  vec3 look = normalize(eye - at);
  float glint = pow(max(0.0, dot(normal, normalize(look + sun))), 40.0) * shine * straight;
  return own * light + sunColor * glint;
}
// Towards the edge of the stage it gets dark
vec3 staged(vec3 own, vec3 at) {
  if (air.x > 1.5) {
    vec3 from = at - eye;
    float away = length(from) / air.y;
    return mix(own, skyAt(normalize(vec3(from.xy, max(0.0, from.z)))), 1.0 - exp(-3.0 * away * away));
  }
  if (air.x > 0.5) return own;
  float far = length(at.xy - stage.xy) / stage.w;
  return mix(own, fog, smoothstep(0.62, 1.5, far));
}
// An even pattern of points, to draw something half
float grain() { return fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711056, 0.00583715)))); }
vec3 bright(vec3 own) {
  // Soft in the light parts, as in films
  own *= 0.62;
  own = own * (2.51 * own + 0.03) / (own * (2.43 * own + 0.59) + 0.14);
  return pow(clamp(own, 0.0, 1.0), vec3(1.0 / 2.2));
}`;

export const NOTHING = `#version 300 es
precision mediump float;
void main() {}`;

const NOISE = `
float hash(vec2 at) { return fract(sin(dot(at, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 at) {
  vec2 cell = floor(at), in_ = fract(at);
  in_ = in_ * in_ * (3.0 - 2.0 * in_);
  return mix(mix(hash(cell), hash(cell + vec2(1, 0)), in_.x), mix(hash(cell + vec2(0, 1)), hash(cell + vec2(1, 1)), in_.x), in_.y);
}`;

export const TERRAIN = [
  `${PLACE}
layout(location = 0) in vec3 at;
layout(location = 1) in vec3 normal;
out vec3 point, looks;
void main() { gl_Position = place(at, 0.0); point = at; looks = normal; }`,
  `${LIGHT}
${NOISE}
uniform sampler2D walkable;
uniform vec4 field; // west and north, and how wide and high it is
uniform vec3 ground, wild, rock, edge;
uniform float isBridge;
uniform sampler2D paint; // a picture that lies on the ground, such as a heatmap
uniform vec4 painted; // its west and north, and how wide and high it is
uniform float strength;
uniform sampler2D tints; // the colors of the regions of a continent: the ground, beside it and where it is steep, one below the other
uniform float isTinted;
in vec3 point, looks;
vec4 tint(float band) {
  vec2 there = clamp((point.xy - field.xy) * vec2(1.0, -1.0) / field.zw, 0.008, 0.992);
  vec4 found = texture(tints, vec2(there.x, (there.y + band) / 3.0));
  return vec4(pow(found.rgb, vec3(2.2)), found.a);
}
void main() {
  // Half as smooth as it is and half in facets, as cut from wood
  vec3 facet = normalize(cross(dFdx(point), dFdy(point)));
  if (facet.z < 0.0) facet = -facet;
  vec3 normal = normalize(normalize(looks) + facet * 0.9);
  float walk = max(isBridge, texture(walkable, (point.xy - field.xy) * vec2(1.0, -1.0) / field.zw).r);
  // From far away it would only flicker
  float each = length(fwidth(point.xy));
  float rough = mix(noise(point.xy / 210.0), 0.5, smoothstep(60.0, 200.0, each)) * 0.6 + mix(noise(point.xy / 47.0), 0.5, smoothstep(15.0, 50.0, each)) * 0.4;
  vec3 beyond = mix(isTinted > 0.5 ? tint(1.0).rgb : wild, isTinted > 0.5 ? tint(2.0).rgb : rock, smoothstep(0.86, 0.6, normal.z));
  vec3 own = mix(beyond, isTinted > 0.5 ? tint(0.0).rgb : ground, smoothstep(0.42, 0.58, walk)) * (0.84 + 0.32 * rough);
  float rim = smoothstep(0.3, 0.5, walk) * smoothstep(0.72, 0.5, walk);
  own = mix(own, edge, rim * 0.5);
  if (isTinted > 0.5) own *= mix(0.05, 1.0, smoothstep(0.0, 1.0, tint(0.0).a));
  vec3 all = bright(staged(lit(own, point, normal, 0.0), point));
  if (strength > 0.0) {
    vec2 there = (point.xy - painted.xy) * vec2(1.0, -1.0) / painted.zw;
    vec4 cover = texture(paint, there);
    float isOn = step(0.0, min(there.x, there.y)) * step(max(there.x, there.y), 1.0) * smoothstep(0.42, 0.58, walk);
    // Its colors mean something, so light and shadow only change them a little
    float light = dot(lit(vec3(1.0), point, normal, 0.0), vec3(0.333));
    all = mix(all, cover.rgb * (0.8 + 0.2 * smoothstep(0.4, 2.2, light)), cover.a * strength * isOn);
  }
  color = vec4(all, 1.0);
}`,
] as const;

export const BOXES = [
  `${PLACE}
layout(location = 0) in vec3 corner;
layout(location = 1) in vec3 side;
layout(location = 2) in vec3 middle;
layout(location = 3) in vec3 halves;
layout(location = 4) in vec3 along;
layout(location = 5) in vec3 across;
layout(location = 6) in float chance;
out vec3 point, looks, inside;
flat out vec3 size;
flat out float luck;
void main() {
  vec3 upwards = cross(along, across);
  vec3 own = corner * halves;
  point = middle + along * own.x + across * own.y + upwards * own.z;
  looks = along * side.x + across * side.y + upwards * side.z;
  inside = own; size = halves; luck = chance;
  gl_Position = place(point, 0.0);
}`,
  `${LIGHT}
${NOISE}
uniform vec3 wall, roof, trim;
uniform float open; // how much of what is before the middle is cut away
uniform vec4 watched[8]; // whom nothing should hide: where they are in the picture, how far away, and how large
in vec3 point, looks, inside;
flat in vec3 size;
flat in float luck;
void main() {
  vec3 from = point - eye;
  float deep = dot(from, forward);
  float middle = dot(stage.xyz - eye, forward);
  if (deep < middle * 0.985 && point.z > stage.z + 30.0) {
    float away = length(vec2(dot(from, right) * lens.x / lens.y, dot(from, up)) / deep) * lens.y;
    float hole = smoothstep(0.98, 0.5, away) * open;
    if (hole > grain()) discard;
  }
  // On a map nothing stands right before the eye
  if (air.x > 0.5 && smoothstep(0.75, 0.55, deep / middle) * open > grain()) discard;
  vec2 seen = vec2(dot(from, right) * lens.x, dot(from, up) * lens.y) / deep;
  for (int i = 0; i < 8; i++) {
    if (deep > watched[i].z) continue;
    float away = length((seen - watched[i].xy) * vec2(lens.y / lens.x, 1.0)) / watched[i].w;
    if (smoothstep(1.0, 0.6, away) * open > grain()) discard;
  }
  vec3 normal = normalize(looks);
  vec3 own = mix(wall, roof, smoothstep(0.35, 0.8, normal.z));
  own = mix(own, own.zxy, 0.12 * fract(luck * 7.0)) * (0.72 + 0.5 * luck);
  own *= 0.88 + 0.24 * noise(point.xy / 60.0 + point.z / 35.0);
  // A lighter edge, as on carved wood
  vec3 left = size - abs(inside);
  float second = left.x + left.y + left.z - min(left.x, min(left.y, left.z)) - max(left.x, max(left.y, left.z));
  own = mix(own, trim, smoothstep(9.0, 3.0, second) * smoothstep(14.0, 5.0, length(fwidth(point))) * 0.45);
  color = vec4(bright(staged(lit(own, point, normal, 0.05), point)), 1.0);
}`,
] as const;

/** How many numbers a miniature needs beside its model: see `Figures` in picture.ts. */
export const OF_FIGURE = 20;

/** Miniatures and gates. */
export const FIGURES = [
  `${PLACE}
layout(location = 0) in vec3 corner;
layout(location = 1) in vec3 side;
layout(location = 2) in vec2 made; // the paint and the part
layout(location = 3) in vec4 stands; // the place and the direction
layout(location = 4) in vec4 cloth; // and the size
layout(location = 5) in vec4 team; // and the flash of a hit
layout(location = 6) in vec4 moves; // the step, how much it walks, the strike and the cast
layout(location = 7) in vec4 state; // how far it fell, how much is seen, the glow of a boss, and a chance
uniform vec3 stretch; // only for gates
out vec3 point, looks;
flat out vec3 clothColor, teamColor;
flat out float paint;
flat out vec4 now;
vec3 pitched(vec3 at, float angle) { float s = sin(angle), c = cos(angle); return vec3(at.x * c + at.z * s, at.y, at.z * c - at.x * s); }
void main() {
  vec3 at = corner * stretch, normal = side / stretch;
  float part = made.y, swing = sin(moves.x), walk = moves.y;
  if (part == 1.0 || part == 2.0) {
    float hand = part == 1.0 ? 1.0 : -1.0;
    // Up and quickly down again
    float strike = moves.z <= 0.0 ? 0.0 : moves.z < 0.4 ? -1.9 * smoothstep(0.0, 0.4, moves.z) : mix(-1.9, 0.7, smoothstep(0.4, 0.62, moves.z)) * smoothstep(1.0, 0.75, moves.z);
    float angle = swing * walk * 0.32 * hand + (part == 1.0 ? strike : strike * 0.25) - moves.w * (part == 1.0 ? 1.25 : 0.9);
    vec3 joint = vec3(0.0, 0.0, 72.0);
    at = pitched(at - joint, angle) + joint;
    normal = pitched(normal, angle);
  } else if (part == 3.0 || part == 4.0) {
    float angle = swing * walk * (part == 3.0 ? 0.62 : -0.62);
    vec3 joint = vec3(0.0, 0.0, 38.0);
    at = pitched(at - joint, angle) + joint;
    normal = pitched(normal, angle);
  }
  if (part < 5.0) {
    // It bends a little with each step, and forward when it strikes
    at.z += abs(cos(moves.x)) * walk * 4.0;
    float bend = walk * 0.1 + (moves.z > 0.4 ? 0.2 * smoothstep(1.0, 0.6, moves.z) : 0.0) - moves.w * 0.08;
    at = pitched(at, bend); normal = pitched(normal, bend);
  }
  if (state.x > 0.0) {
    // The whole miniature tips over the edge of its stand, backwards
    float angle = -state.x * 1.5;
    vec3 joint = vec3(-30.0, 0.0, 0.0);
    at = pitched(at - joint, angle) + joint;
    normal = pitched(normal, angle);
  }
  float s = sin(stands.w), c = cos(stands.w);
  at *= cloth.w;
  point = stands.xyz + vec3(at.x * c - at.y * s, at.x * s + at.y * c, at.z);
  looks = vec3(normal.x * c - normal.y * s, normal.x * s + normal.y * c, normal.z);
  clothColor = cloth.rgb; teamColor = team.rgb; paint = made.x;
  now = vec4(team.w, state.y, state.z, state.x);
  gl_Position = place(point, 0.0);
}`,
  `${LIGHT}
uniform float ghostly;
uniform float hidden; // 1 for what is behind a wall
uniform float time;
in vec3 point, looks;
flat in vec3 clothColor, teamColor;
flat in float paint;
flat in vec4 now; // the flash, how much is seen, the glow and how far it fell
void main() {
  if (now.y < 0.995 && now.y <= grain()) discard;
  if (hidden > 0.5) {
    if (grain() > 0.72) discard;
    color = vec4(bright(teamColor * 0.9), 1.0);
    return;
  }
  vec3 normal = normalize(looks);
  vec3 look = normalize(eye - point);
  vec3 own = clothColor;
  float shine = 0.06, shown = 0.0;
  int which = int(paint + 0.5);
  if (which == 1) own = vec3(0.62, 0.43, 0.32);
  else if (which == 2) { own = vec3(0.42, 0.44, 0.48); shine = 0.9; }
  else if (which == 3) own = vec3(0.17, 0.1, 0.065);
  else if (which == 4) { own = teamColor; shown = 0.22; shine = 0.3; }
  else if (which == 5) { own = mix(clothColor, vec3(1.0), 0.25); shown = 0.75; }
  else if (which == 6) own = vec3(0.3, 0.17, 0.08);
  else if (which == 7) own = vec3(0.68, 0.64, 0.54);
  else if (which == 8) own = vec3(0.05, 0.045, 0.06);
  float edge = pow(1.0 - max(0.0, dot(normal, look)), 3.0);
  float dead = smoothstep(0.7, 1.0, now.w);
  own = mix(own, vec3(dot(own, vec3(0.3, 0.55, 0.15))) * 0.55, dead * 0.75);
  shown *= 1.0 - dead;
  vec3 all = lit(own, point, normal, shine) * (1.0 - shown * 0.4) + own * shown;
  // A light edge parts them from the ground, and bosses glow
  all += edge * (skyColor * 0.5 + clothColor * now.z * (1.6 + 0.5 * sin(time * 4.0))) * (1.0 - dead);
  all += ghostly * clothColor * (0.3 + edge * 1.2);
  all = mix(all, vec3(2.2, 1.9, 1.6), now.x);
  color = vec4(bright(staged(all, point)), 1.0);
}`,
] as const;

/** How many numbers a light needs: see `Lights` in picture.ts. */
export const OF_LIGHT = 12;

/** Sparks, beams, rings on the ground and pillars. They add their light to what is there. */
export const LIGHTS = [
  `${PLACE}
layout(location = 0) in vec2 corner; // from -1 to 1
layout(location = 1) in vec4 one; // a place and the size
layout(location = 2) in vec4 other; // another place, and what it is
layout(location = 3) in vec4 tint; // and how strong
out vec2 at;
flat out vec4 own;
flat out vec2 kind;
void main() {
  at = corner; own = tint; kind = vec2(other.w, other.x);
  float is = other.w;
  vec3 point;
  if (is < 0.5) point = one.xyz + (right * corner.x + up * corner.y) * one.w;
  else if (is < 1.5) point = one.xyz + vec3(corner, 0.0) * one.w + vec3(0.0, 0.0, 6.0);
  else {
    vec3 far = is < 2.5 ? other.xyz : one.xyz + vec3(0.0, 0.0, other.z);
    vec3 along = normalize(far - one.xyz + vec3(0.0, 0.0, 0.001));
    vec3 sideways = normalize(cross(along, one.xyz - eye));
    point = mix(one.xyz, far, corner.y * 0.5 + 0.5) + sideways * corner.x * one.w;
  }
  gl_Position = place(point, is > 0.5 && is < 1.5 ? 0.006 : 0.0);
}`,
  `#version 300 es
precision highp float;
in vec2 at;
flat in vec4 own;
flat in vec2 kind;
out vec4 color;
void main() {
  float strong;
  if (kind.x < 0.5) { float far = length(at); strong = pow(max(0.0, 1.0 - far), 2.2) + smoothstep(0.24, 0.0, far) * 0.8; }
  else if (kind.x < 1.5) {
    float far = length(at);
    // The part that is full begins in the north and goes to the right
    float turn = fract(atan(at.x, at.y) / 6.2831853 + 1.0);
    float isFull = step(turn, kind.y);
    strong = smoothstep(0.8, 0.88, far) * smoothstep(1.0, 0.93, far) * mix(0.22, 1.0, isFull) + 0.16 * smoothstep(1.0, 0.1, far) * isFull;
  } else if (kind.x < 2.5) strong = pow(1.0 - abs(at.x), 1.6) * smoothstep(-1.0, 0.9, at.y);
  else strong = pow(1.0 - abs(at.x), 1.5) * smoothstep(1.0, -1.0, at.y);
  color = vec4(own.rgb * own.a * strong, 0.0);
}`,
] as const;

/** The sky behind everything: one triangle over the whole picture. */
export const SKY = [
  `#version 300 es
out vec2 seen;
void main() {
  seen = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0);
  gl_Position = vec4(seen, 0.0, 1.0);
}`,
  `${LIGHT}
${NOISE}
uniform float time;
in vec2 seen;
void main() {
  vec3 way = normalize(forward + right * seen.x / lens.x + up * seen.y / lens.y);
  vec3 all = skyAt(way);
  if (way.z > 0.0) {
    // Clouds on a plane far above
    vec2 at = way.xy / (way.z + 0.12) * 1.6 + time * 0.004;
    float cloud = noise(at) * 0.5 + noise(at * 2.3) * 0.28 + noise(at * 5.1) * 0.14 + noise(at * 11.0) * 0.08;
    all = mix(all, sunColor * 0.42 + skyColor * 0.55, smoothstep(0.52, 0.82, cloud) * 0.7 * smoothstep(0.02, 0.25, way.z));
  }
  color = vec4(bright(all), 1.0);
}`,
] as const;

/** Puts the first lines before a program. For the shadows only the places count. */
export const wholeOf = (source: string, isForShadows: boolean) => (source.startsWith("#version") ? source : `#version 300 es\n${isForShadows ? "#define SHADOWS\n" : ""}${source}`);
