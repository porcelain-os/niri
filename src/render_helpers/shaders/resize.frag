// Porcelain: the frame glides to its new size while the contents keep their scale (the deck's
// Motion · Windows slide: maximize "frame glides, text not stretched"). The old and the new
// pictures are drawn at their real size from the top left, cropped to the animated frame, and
// crossfade.
float porcelain_inside(vec3 coords_geo) {
    return step(0.0, coords_geo.x) * step(0.0, coords_geo.y)
        * step(coords_geo.x, 1.0) * step(coords_geo.y, 1.0);
}

vec4 resize_color(vec3 coords_curr_geo, vec3 size_curr_geo) {
    vec3 coords_prev_geo = niri_curr_geo_to_prev_geo * coords_curr_geo;
    vec3 coords_tex_prev = niri_geo_to_tex_prev * coords_prev_geo;
    vec4 color_prev = texture2D(niri_tex_prev, coords_tex_prev.st)
        * porcelain_inside(coords_prev_geo);

    vec3 coords_next_geo = niri_curr_geo_to_next_geo * coords_curr_geo;
    vec3 coords_tex_next = niri_geo_to_tex_next * coords_next_geo;
    vec4 color_next = texture2D(niri_tex_next, coords_tex_next.st)
        * porcelain_inside(coords_next_geo);

    vec4 color = mix(color_prev, color_next, niri_clamped_progress);
    return color;
}
