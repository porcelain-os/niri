#version 100

precision highp float;

varying vec2 v_coords;

uniform sampler2D tex;
uniform vec2 half_pixel;
uniform float offset;
// Porcelain: how much more colorful the result gets.
uniform float saturation;

void main() {
    vec2 o = half_pixel * offset;

    vec4 sum = texture2D(tex, v_coords) * 4.0;
    sum += texture2D(tex, v_coords + vec2(-o.x, -o.y));
    sum += texture2D(tex, v_coords + vec2( o.x, -o.y));
    sum += texture2D(tex, v_coords + vec2(-o.x,  o.y));
    sum += texture2D(tex, v_coords + vec2( o.x,  o.y));

    sum /= 8.0;

    if (saturation != 1.0) {
        const vec3 w = vec3(0.2126, 0.7152, 0.0722);
        sum.rgb = mix(vec3(dot(sum.rgb, w)), sum.rgb, saturation);
    }

    gl_FragColor = sum;
}
