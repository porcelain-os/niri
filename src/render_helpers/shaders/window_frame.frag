// Porcelain: a window's soft shadow and the light along its edge.
precision highp float;

#if defined(DEBUG_FLAGS)
uniform float niri_tint;
#endif

uniform float niri_alpha;
uniform float niri_scale;

uniform vec2 niri_size;
varying vec2 niri_v_coords;

// The window within the area drawn, in logical pixels.
uniform vec2 window_loc;
uniform vec2 window_size;
uniform vec4 corner_radius;

uniform vec4 shadow_color;
// How far the shadow reaches and how far down it sits.
uniform vec2 shadow_shape;

// White at the start (top left), in the middle and at the end of the edge.
uniform vec3 edge_strength;
uniform float edge_width;
uniform vec2 edge_direction;
uniform float edge_middle;

float niri_rounding_alpha(vec2 coords, vec2 size, vec4 corner_radius);

// Distance to the edge of a rounded box: negative inside.
float edge_distance(vec2 coords, vec2 size) {
    vec2 from_center = coords - size * 0.5;
    vec2 side = from_center.x < 0.0 ? corner_radius.xw : corner_radius.yz;
    float radius = from_center.y < 0.0 ? side.x : side.y;
    vec2 q = abs(from_center) - size * 0.5 + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

void main() {
    // The area is as far around the window on every side. (niri_size is in pixels as drawn, so it
    // changes with the display's scale and the overview's zoom.)
    vec2 coords = niri_v_coords * (window_size + 2.0 * window_loc) - window_loc;

    float inside = 0.0;
    if (0.0 <= coords.x && coords.x <= window_size.x && 0.0 <= coords.y && coords.y <= window_size.y)
        inside = niri_rounding_alpha(coords, window_size, corner_radius);

    // The shadow, only outside the window.
    float far = edge_distance(coords - vec2(0.0, shadow_shape.y), window_size) / shadow_shape.x;
    far = clamp(far, 0.0, 1.0);
    vec4 color = shadow_color * (exp(-4.5 * far * far) * (1.0 - far) * (1.0 - inside));

    // The edge light, only within the window.
    float ring = clamp((edge_distance(coords, window_size) + edge_width) * niri_scale + 0.5, 0.0, 1.0);
    if (ring * inside > 0.0) {
        float along = dot(coords - window_size * 0.5, edge_direction)
            / dot(window_size, abs(edge_direction)) + 0.5;
        float strength = edge_strength.y;
        if (along < edge_middle)
            strength = mix(edge_strength.x, edge_strength.y, along / edge_middle);
        else if (along > 1.0 - edge_middle)
            strength = mix(edge_strength.z, edge_strength.y, (1.0 - along) / edge_middle);
        color += vec4(strength * ring * inside);
    }

    color = color * niri_alpha;

#if defined(DEBUG_FLAGS)
    if (niri_tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif

    gl_FragColor = color;
}
