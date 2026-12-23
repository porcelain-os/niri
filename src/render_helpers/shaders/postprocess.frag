uniform float noise;
uniform float saturation;
uniform vec4 bg_color;
// Porcelain: how the glass holds back what is behind it: 0 not at all, 1 its brightness (dark mode)
// or 2 its darkness (light mode); from which amount on; and the most it lets through.
uniform vec3 hold;

// Sin-less white noise by David Hoskins (MIT License).
// https://www.shadertoy.com/view/4djSRW
float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

vec3 saturate(vec3 color, float sat) {
    const vec3 w = vec3(0.2126, 0.7152, 0.0722);
    return mix(vec3(dot(color, w)), color, sat);
}

// x up to `from`, then ever slower toward `most`, which it never passes.
float hold_back(float x, float from, float most) {
    return x < from ? x : from + (most - from) * (1.0 - exp((from - x) / (most - from)));
}

// Keeps text readable, whatever is behind the glass.
vec3 hold_color(vec3 color) {
    const vec3 w = vec3(0.2126, 0.7152, 0.0722);
    if (hold.x == 1.0) {
        // Saturated colors count for more than their luma, or bright blue would slip through.
        float bright = sqrt(dot(color * color, w));
        return color * (hold_back(bright, hold.y, hold.z) / max(bright, 0.0001));
    }
    float dark = 1.0 - dot(color, w);
    return mix(vec3(1.0), color, hold_back(dark, hold.y, hold.z) / max(dark, 0.0001));
}

vec4 postprocess(vec4 color) {
    if (saturation != 1.0) {
        color.rgb = saturate(color.rgb, saturation);
    }

    if (hold.x != 0.0) {
        color.rgb = hold_color(color.rgb);
    }

    if (noise > 0.0) {
        vec2 uv = gl_FragCoord.xy;
        color.rgb += (hash12(uv) - 0.5) * noise;
    }

    // Mix bg_color behind the texture (both premultiplied alpha).
    color = color + bg_color * (1.0 - color.a);

    return color;
}
