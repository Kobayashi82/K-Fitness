//! El nombre de una receta ajustada, dicho como lo diría cualquiera: «Pisto con huevo», con patatas en vez de huevo, es
//! «Pisto con patatas»; con patatas además, «Pisto con huevo y patatas»; y sin pan, «Pisto con huevo, sin pan».

use super::*;

/// Lo que no se dice en un nombre, se ponga o se quite.
const QUIET: [&str; 4] = ["aceite", "sal", "especias", "limon"];

/// Cómo se dice un alimento en el nombre de un plato y otras formas en las que puede salir en él. Lo que no está aquí, por
/// su nombre de la tabla sin los apellidos (`CUT`). El plural da igual al buscarlo.
const WORDS: [(&str, &str, &[&str]); 53] = [
    ("huevo", "huevo", &[]),
    ("tomate", "tomate", &[]),
    ("tomate_triturado", "tomate", &[]),
    ("cebolla", "cebolla", &[]),
    ("zanahoria", "zanahoria", &[]),
    ("puerro", "puerro", &[]),
    ("ajo", "ajo", &[]),
    ("manzana", "manzana", &[]),
    ("platano", "plátano", &[]),
    ("naranja", "naranja", &[]),
    ("pera", "pera", &[]),
    ("kiwi", "kiwi", &[]),
    ("mandarina", "mandarina", &[]),
    ("caqui", "caqui", &[]),
    ("maiz", "maíz", &[]),
    ("aceitunas", "aceitunas", &[]),
    ("alubias", "alubias", &["alubias blancas"]),
    ("alubias_rojas", "alubias rojas", &["alubias"]),
    ("pimiento_rojo", "pimiento rojo", &["pimiento"]),
    ("pimiento_verde", "pimiento verde", &["pimiento"]),
    ("queso", "queso", &[]),
    ("queso_curado", "queso curado", &["queso"]),
    ("feta", "feta", &["queso feta"]),
    ("pollo", "pollo", &[]),
    ("pavo", "pavo", &[]),
    ("filete_pavo", "pavo", &["filete de pavo"]),
    ("ternera", "ternera", &["filete de ternera"]),
    ("lomo_cerdo", "lomo", &[]),
    ("lomo", "lomo", &[]),
    ("pinchitos", "pinchitos", &[]),
    ("hamburguesa_pollo", "hamburguesa de pollo", &[]),
    ("hamburguesa", "hamburguesa de ternera", &["hamburguesa"]),
    ("gambas_peladas", "gambas", &[]),
    ("pan", "pan", &["tostada", "tostas"]),
    ("pan_blanco", "pan", &["tostada", "tostas"]),
    ("tortilla_trigo", "tortillas de trigo", &["tortillas"]),
    ("torta_arroz", "tortitas de arroz", &[]),
    ("picos", "picos", &[]),
    ("pasta", "pasta", &["macarrones", "espaguetis", "fideos"]),
    ("pasta_cocida", "pasta", &[]),
    ("arroz_cocido", "arroz", &[]),
    ("avena", "avena", &[]),
    ("palomitas", "palomitas", &["palomitas caseras"]),
    ("chocolate", "chocolate negro", &["chocolate", "onza de chocolate", "dos onzas de chocolate negro"]),
    ("pipas", "pipas", &[]),
    ("pipas_cascara", "pipas", &[]),
    ("pistachos_cascara", "pistachos", &[]),
    ("patatas_fritas", "patatas fritas", &[]),
    ("patatas_bolsa", "patatas de bolsa", &[]),
    ("tortilla_patata", "tortilla de patata", &[]),
    ("croquetas", "croquetas", &[]),
    ("galletas", "galletas", &[]),
    ("refresco", "refresco", &[]),
];

const CUT: [&str; 14] =
    [" cocid", " al natural", " congelad", " fresca", " en aceite", " en lonchas", " (", " de Burgos", " natural", " integral", " semidesnatada", " entera", " desnatada", " trigueros"];

/// Un alimento, como sale en los nombres.
struct Food {
    /// Como se dice, y su nombre entero en minúsculas.
    title: String,
    full: String,
    /// Las formas en las que puede salir.
    forms: Vec<String>,
}

impl Food {
    fn table(id: &str) -> Option<Food> {
        let name = &BOOK.ingredients.get(id)?.name;
        let (title, more) = match WORDS.iter().find(|w| w.0 == id) {
            Some((_, t, more)) => (t.to_string(), *more),
            None => (CUT.iter().filter_map(|c| name.find(c)).min().map_or(name.as_str(), |i| &name[..i]).to_lowercase(), [].as_slice()),
        };
        Some(Food { forms: std::iter::once(title.clone()).chain(more.iter().map(|m| m.to_string())).collect(), title, full: name.to_lowercase() })
    }

    fn other(e: &Extra) -> Food {
        let t = e.name.trim().to_lowercase();
        Food { title: t.clone(), full: t.clone(), forms: vec![t] }
    }

    /// Cuántas palabras de `words` son este alimento, si empiezan por él.
    fn leads(&self, words: &[&str]) -> Option<usize> {
        let skip = words.iter().take(1).filter(|w| ["un", "una", "unos", "unas"].contains(&w.to_lowercase().as_str())).count();
        self.forms
            .iter()
            .filter_map(|f| {
                let f: Vec<String> = f.split(' ').map(stem).collect();
                (words.len() >= skip + f.len() && words[skip..].iter().zip(&f).all(|(w, f)| stem(w) == *f)).then_some(skip + f.len())
            })
            .max()
    }
}

/// Una palabra sin tildes, mayúsculas, plural ni comas: «Champiñones,» y «champiñón» son la misma.
fn stem(w: &str) -> String {
    let w: String = w.trim_end_matches(',').to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).collect();
    let w = w.strip_suffix('s').unwrap_or(&w);
    w.strip_suffix('e').unwrap_or(w).to_string()
}

/// Un trozo del nombre: «con» y lo que va con ello. El primero no lleva nada delante.
#[derive(Default)]
struct Group {
    prep: String,
    items: Vec<String>,
    /// Como estaba escrito, mientras no se cambie.
    text: Option<String>,
    /// La lista sigue en el trozo siguiente: «leche, tostada» con «aceite y una naranja».
    open: bool,
}

impl Group {
    fn new(prep: &str) -> Group {
        Group { prep: prep.into(), items: vec![String::new()], text: Some(String::new()), open: false }
    }
}

fn join(l: &[String], last: &str) -> String {
    match l {
        [] => String::new(),
        [a] => a.clone(),
        [a @ .., z] => {
            let i = stem(z);
            let last = if last == "y" && (i.starts_with('i') || i.starts_with("hi")) && !i.starts_with("hie") { "e" } else { last };
            format!("{} {last} {z}", a.join(", "))
        }
    }
}

fn write(groups: &[Group]) -> String {
    let goes_on = |i: usize| groups[i].open && groups.get(i + 1).is_some_and(|g| g.items.len() > 1);
    let one = |(i, g): (usize, &Group)| {
        let list = if goes_on(i) { g.items.join(", ") } else if g.open { join(&g.items, "y") } else { g.text.clone().unwrap_or_else(|| join(&g.items, "y")) };
        format!("{} {list}", g.prep).trim().to_string()
    };
    groups.iter().enumerate().filter(|(_, g)| !g.items.is_empty()).map(one).collect::<Vec<_>>().join(" ")
}

/// El nombre por trozos: «Garbanzos», «con» [«espinacas», «huevo»]. Los alimentos de `foods` no se parten («tortitas de arroz»).
/// Si está escrito de una forma que no se entiende, nada.
fn read(name: &str, foods: &[&Food]) -> Option<Vec<Group>> {
    let words: Vec<&str> = name.split(' ').collect();
    let mut groups = vec![Group::new("")];
    let mut i = 0;
    while i < words.len() {
        let g = groups.last_mut().expect("siempre hay uno");
        let item = g.items.last_mut().expect("siempre hay uno");
        let n = if item.is_empty() { foods.iter().filter_map(|f| f.leads(&words[i..])).max().unwrap_or(1) } else { 1 };
        let text = words[i..i + n].join(" ");
        if ["con", "de"].contains(&words[i]) && !item.is_empty() {
            groups.push(Group::new(words[i]));
            i += 1;
            continue;
        }
        if let Some(t) = &mut g.text {
            *t = format!("{t} {text}").trim().to_string();
        }
        match words[i] {
            "y" | "e" if !item.is_empty() => g.items.push(String::new()),
            _ => {
                if !item.is_empty() {
                    item.push(' ');
                }
                item.push_str(text.trim_end_matches(','));
                if text.ends_with(',') {
                    g.items.push(String::new());
                }
            }
        }
        i += n;
    }
    for g in &mut groups {
        g.open = g.items.len() > 1 && g.text.as_ref().is_some_and(|t| !t.contains(" y ") && !t.contains(" e "));
    }
    (write(&groups) == name && groups.iter().all(|g| g.items.iter().all(|i| !i.is_empty()))).then_some(groups)
}

/// Cómo se llama `base` con estos ingredientes.
pub(super) fn title(base: &Recipe, con: &BTreeMap<String, f64>, extra: &[Extra]) -> String {
    let has = |l: &BTreeMap<String, f64>, i: &str| l.get(i).is_some_and(|g| *g > 0.0);
    let other = |l: &[Extra], e: &Extra| l.iter().any(|x| x.name == e.name);
    let loud = |i: &str| !QUIET.contains(&i);
    let mut more: Vec<String> = con.keys().filter(|i| has(con, i) && !has(&base.con, i) && loud(i)).filter_map(|i| Food::table(i)).chain(extra.iter().filter(|e| !other(&base.extra, e)).map(Food::other)).map(|f| f.title).collect();
    more.dedup();
    // Lo de la receta: el alimento, si se ha quitado, y si se dice cuando no sale en el nombre.
    let mut foods: Vec<(Food, bool, bool)> = base.con.keys().filter_map(|i| Some((Food::table(i)?, !has(con, i), loud(i)))).chain(base.extra.iter().map(|e| (Food::other(e), !other(extra, e), true))).collect();
    // Cambiar una leche por otra, o un pan por otro, no cambia el nombre.
    more.retain(|m| match foods.iter().position(|(f, gone, _)| *gone && f.title == *m) {
        Some(i) => {
            foods.remove(i);
            false
        }
        None => true,
    });
    let known = read(&base.nombre, &foods.iter().map(|f| &f.0).collect::<Vec<_>>());
    let whole = known.is_none();
    let mut groups = known.unwrap_or_else(|| vec![Group { items: vec![base.nombre.clone()], ..Default::default() }]);
    let mut more = std::collections::VecDeque::from(more);
    let mut said = vec![false; foods.len()];
    // La leche del café solo se cambia por otra: sin ella es «Café y tostada», no «Café con nueces y tostada».
    let coffee = !whole && groups.len() > 1 && groups[0].items.len() == 1 && groups[1].prep == "con" && groups[1].items[0] == "leche";
    if let Some(n) = foods.iter().position(|(f, gone, _)| coffee && *gone && f.title == "leche") {
        said[n] = true;
        if let Some(m) = more.iter().position(|m| m.starts_with("leche") || m.starts_with("bebida")) {
            groups[1].items[0] = more.remove(m).unwrap_or_default();
            groups[1].text = None;
        } else {
            let Group { items, open, .. } = groups.remove(1);
            groups[0].items.extend(items.into_iter().skip(1));
            (groups[0].text, groups[0].open) = (None, open);
        }
    }
    for g in 0..if whole { 0 } else { groups.len() } {
        let mut i = 0;
        while i < groups[g].items.len() {
            let words: Vec<&str> = groups[g].items[i].split(' ').collect();
            // El que mejor encaja; si también es algo que sigue ahí, no se toca.
            let best = foods.iter().filter_map(|f| f.0.leads(&words)).max();
            let who: Vec<usize> = (0..foods.len()).filter(|n| best.is_some() && foods[*n].0.leads(&words) == best).collect();
            if who.is_empty() || who.iter().any(|n| !foods[*n].1) {
                i += 1;
                continue;
            }
            let rest = &words[best.unwrap_or(0)..];
            let rest = if rest.first().is_some_and(|w| ["a", "al", "en"].contains(w)) { format!(" {}", rest.join(" ")) } else { String::new() };
            if let Some(new) = more.pop_front() {
                groups[g].items[i] = new + &rest;
                i += 1;
            } else if g > 0 || groups[0].items.len() > 1 {
                groups[g].items.remove(i);
                // «Café con leche y tostada con tomate», sin la tostada: «Café con leche y tomate».
                if g > 0 && i > 0 && i == groups[g].items.len() && groups[g].prep == "con" && groups.get(g + 1).is_some_and(|n| n.prep == "con") {
                    let next = std::mem::take(&mut groups[g + 1].items);
                    groups[g].items.extend(next);
                    groups[g].open = false;
                }
            } else {
                // Sin esto, el plato se quedaría sin nombre.
                i += 1;
                continue;
            }
            groups[g].text = None;
            who.iter().for_each(|n| said[*n] = true);
        }
    }
    groups.retain(|g| !g.items.is_empty());
    if !more.is_empty() {
        let alone = groups.len() == 1 && groups[0].items.len() > 1;
        match groups.last_mut() {
            Some(g) if g.prep == "con" || alone => {
                g.text = None;
                g.items.extend(more);
            }
            _ => groups.push(Group { prep: "con".into(), items: more.into(), ..Default::default() }),
        }
    }
    let mut name = write(&groups);
    let less: Vec<String> = (0..foods.len())
        .filter(|n| foods[*n].1 && foods[*n].2 && !said[*n])
        .map(|n| {
            let f = &foods[n].0;
            // «sin tomate triturado», si lleva otro tomate.
            if foods.iter().any(|(x, gone, _)| !gone && x.title == f.title) { f.full.clone() } else { f.title.clone() }
        })
        .collect();
    if !less.is_empty() {
        name += &format!(", sin {}", join(&less, "ni"));
    }
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().chain(c).take(200).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(id: &str, less: &[&str], more: &[&str]) -> String {
        let r = recipe(id).unwrap();
        let con = r.con.iter().filter(|(i, _)| !less.contains(&i.as_str())).map(|(i, g)| (i.clone(), *g)).chain(more.iter().map(|i| (i.to_string(), 100.0))).collect();
        title(r, &con, &[])
    }

    fn by_name(n: &str) -> &'static str {
        &BOOK.recipes.iter().find(|r| r.nombre == n).unwrap_or_else(|| panic!("no está {n}")).id
    }

    #[test]
    fn every_name_can_be_read() {
        for r in &BOOK.recipes {
            assert_eq!(title(r, &r.con, &r.extra), r.nombre);
            let foods: Vec<Food> = r.con.keys().filter_map(|i| Food::table(i)).collect();
            let g = read(&r.nombre, &foods.iter().collect::<Vec<_>>()).unwrap_or_else(|| panic!("{}", r.nombre));
            assert!(g.len() > 1 || ![" con ", " de ", " y "].iter().any(|s| r.nombre.contains(s)) || g[0].items.len() > 1, "{}", r.nombre);
        }
        for (id, ..) in WORDS {
            assert!(BOOK.ingredients.contains_key(id), "{id}");
        }
    }

    #[test]
    fn names_sound_natural() {
        for (name, less, more, want) in [
            ("Pisto con huevo", &["huevo"][..], &["patata"][..], "Pisto con patatas"),
            ("Pisto con huevo", &["huevo"], &[], "Pisto"),
            ("Pisto con huevo", &[], &["patata"], "Pisto con huevo y patatas"),
            ("Pisto con huevo", &["pan"], &[], "Pisto con huevo, sin pan"),
            ("Pisto con huevo", &["pan", "cebolla"], &["patata"], "Pisto con huevo y patatas, sin cebolla ni pan"),
            ("Pisto con huevo", &["huevo", "pan"], &["atun", "patata"], "Pisto con atún y patatas, sin pan"),
            ("Pisto con huevo", &["aceite"], &["sal"], "Pisto con huevo"),
            ("Garbanzos con espinacas y huevo", &["huevo"], &[], "Garbanzos con espinacas"),
            ("Garbanzos con espinacas y huevo", &["garbanzos"], &["lentejas"], "Lentejas con espinacas y huevo"),
            ("Garbanzos con espinacas y huevo", &["garbanzos"], &[], "Garbanzos con espinacas y huevo, sin garbanzos"),
            ("Judías verdes con patata y huevo duro", &["huevo"], &["atun"], "Judías verdes con patata y atún"),
            ("Pollo a la plancha con brócoli y patata", &["pollo"], &["merluza"], "Merluza a la plancha con brócoli y patata"),
            ("Tortilla de espinacas y patata", &[], &["atun"], "Tortilla de espinacas y patata con atún"),
            ("Ensalada de garbanzos, tomate, pepino y feta", &["pepino"], &[], "Ensalada de garbanzos, tomate y feta"),
            ("Naranja y almendras", &["naranja"], &[], "Almendras"),
            ("Café con leche, tostada con aceite y una naranja", &["naranja"], &["pera"], "Café con leche, tostada con aceite y pera"),
            ("Naranja y almendras", &[], &["yogur"], "Naranja, almendras y yogur"),
            ("Café con leche y tostada con tomate", &["leche_entera"], &["leche"], "Café con leche y tostada con tomate"),
            ("Café con leche y tostada con tomate", &[], &["jamon_serrano"], "Café con leche y tostada con tomate y jamón serrano"),
            ("Café con leche, tostada con aceite y una naranja", &["naranja"], &[], "Café con leche y tostada con aceite"),
            ("Café con leche, tostada con aceite y una naranja", &["leche_entera"], &[], "Café, tostada con aceite y una naranja"),
            ("Café con leche, tostada con aceite y una naranja", &["pan"], &[], "Café con leche, aceite y una naranja"),
            ("Café con leche y tostada con tomate", &["pan"], &[], "Café con leche y tomate"),
            ("Café con leche y tostada con tomate", &["leche_entera"], &["nueces"], "Café y tostada con tomate y nueces"),
            ("Café con leche, yogur y plátano", &["leche_entera", "yogur"], &[], "Café y plátano"),
            ("Tortitas de arroz con plátano", &["torta_arroz"], &["pan"], "Pan con plátano"),
            ("Patatas guisadas con atún y pimientos", &["pimiento_verde"], &[], "Patatas guisadas con atún y pimientos, sin pimiento verde"),
            ("Una pera y dos onzas de chocolate negro", &["chocolate"], &["nueces"], "Una pera y nueces"),
        ] {
            assert_eq!(named(by_name(name), less, more), want);
        }
    }

    #[test]
    fn own_names_are_left_alone() {
        let r = Recipe { nombre: "Lo de mi madre, y punto".into(), ..recipe("pisto_huevo").unwrap().clone() };
        assert_eq!(title(&r, &r.con, &[]), "Lo de mi madre, y punto");
        let r = Recipe { nombre: "Café, café, y con".into(), ..r };
        assert_eq!(title(&r, &r.con, &[]), "Café, café, y con");
        let salsa = Extra { name: "Iogurt casero".into(), grams: 20.0, kcal100: 60.0, protein100: 3.0, carbs100: 4.0, fat100: 3.0, fiber100: 0.0 };
        let r = recipe("pisto_huevo").unwrap();
        assert_eq!(title(r, &r.con, &[salsa]), "Pisto con huevo e iogurt casero");
    }

    /// Para mirarlos: cada receta sin lo que sale en su nombre, y con patatas en su lugar.
    #[test]
    #[ignore]
    fn all_names() {
        for r in &BOOK.recipes {
            for i in r.con.keys() {
                let (a, b) = (named(&r.id, &[i], &[]), named(&r.id, &[i], &["quinoa"]));
                if !a.contains(", sin ") {
                    println!("{} − {i}: {a} | {b}", r.nombre);
                }
            }
        }
    }
}
