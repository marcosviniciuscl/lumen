//! Vigia a interface: `confirm()` no programa responde depois, e sem `await` apaga antes da resposta
//! (aconteceu com telas e cenas). Toda pergunta passa por `confirmed` (`src/lib/confirm.ts`).

#[test]
fn every_question_waits_for_the_answer() {
    fn walk(dir: &std::path::Path, bad: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, bad);
                continue;
            }
            let name = path.to_string_lossy().replace('\\', "/");
            if !(name.ends_with(".ts") || name.ends_with(".svelte")) || name.ends_with("/lib/confirm.ts") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                let direct = line.match_indices("confirm(").any(|(i, _)| !line[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_'));
                // `confirmed(` só vale esperado.
                let loose = line.match_indices("confirmed(").any(|(i, _)| !line[..i].ends_with("await "));
                if direct || loose {
                    bad.push(format!("{name}:{}", n + 1));
                }
            }
        }
    }
    let mut bad = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src"), &mut bad);
    assert!(bad.is_empty(), "use `await confirmed(...)` de lib/confirm.ts: {bad:?}");
}
