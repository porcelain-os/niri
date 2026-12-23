// Porcelain: the frame glides to its new size while the contents keep their scale (the deck's
// Motion · Windows slide: maximize "frame glides, text not stretched"). The old and the new
// pictures are drawn at their real size from the top left, cropped to the animated frame, and
// crossfade. Where only one of them reaches (the part that a growing window uncovers, or that a
// shrinking one is about to lose), that one is solid: fading it from or to nothing would let the
// desktop show through the window's edge.
float porcelain_inside(vec3 coords_geo) {
    return step(0.0, coords_geo.x) * step(0.0, coords_geo.y)
        * step(coords_geo.x, 1.0) * step(coords_geo.y, 1.0);
}

vec4 resize_color(vec3 coords_curr_geo, vec3 size_curr_geo) {
    vec3 coords_prev_geo = niri_curr_geo_to_prev_geo * coords_curr_geo;
    vec3 coords_tex_prev = niri_geo_to_tex_prev * coords_prev_geo;
    float inside_prev = porcelain_inside(coords_prev_geo);
    vec4 color_prev = texture2D(niri_tex_prev, coords_tex_prev.st) * inside_prev;

    vec3 coords_next_geo = niri_curr_geo_to_next_geo * coords_curr_geo;
    vec3 coords_tex_next = niri_geo_to_tex_next * coords_next_geo;
    float inside_next = porcelain_inside(coords_next_geo);
    vec4 color_next = texture2D(niri_tex_next, coords_tex_next.st) * inside_next;

    // Only the new picture: 1. Only the old one: 0. Both (or neither): the crossfade.
    float progress = mix(niri_clamped_progress, inside_next, abs(inside_next - inside_prev));
    vec4 color = mix(color_prev, color_next, progress);
    return color;
}
