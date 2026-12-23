fn main() {
    for src in ["x^2+2=\\frac{6}{3}", "E = mc^2", "\\frac{6}{3}"] {
        let l = latexcraft_math::layout(src).unwrap();
        println!("=== {src}: w={} h={} d={}", l.width, l.height, l.depth);
        for item in &l.items {
            match item {
                latexcraft_math::Item::Glyph(g) => println!(
                    "  glyph ch={:?} x={:.3} y={:.3} size={:.3} face={:?} w={:.3} h={:.3} d={:.3}",
                    g.ch, g.x, g.y, g.size, g.face, g.width, g.height, g.depth
                ),
                latexcraft_math::Item::Rule(r) => println!(
                    "  rule x={:.3} y={:.3} w={:.3} h={:.3}",
                    r.x, r.y, r.width, r.height
                ),
                latexcraft_math::Item::Path(p) => println!(
                    "  path x={:.3} y={:.3} n={} fill={}",
                    p.x,
                    p.y,
                    p.commands.len(),
                    p.fill
                ),
            }
        }
    }
}
