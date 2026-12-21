//! Qué hay que hacer para cada logro, en una frase: sale al pasar por encima (su petición, 2026-12-21: «Sano y salvo… ¿cómo sé
//! lo que es?»). Va por la serie (el id sin su meta) y la meta.

/// Un número como se lee: 10.000, 21,1.
fn n(v: f64) -> String {
    if v.fract() != 0.0 {
        return format!("{v}").replace('.', ",");
    }
    let s = format!("{}", v as i64);
    if s.len() <= 4 {
        return s;
    }
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// La serie de un logro: «pasos-dia-5000» → «pasos-dia».
pub fn series(id: &str) -> &str {
    id.rsplit_once('-').filter(|(_, t)| t.parse::<f64>().is_ok()).map_or(id, |(k, _)| k)
}

const PASOS: &str = "Los pasos salen de lo andado, tu altura y la velocidad.";

/// La explicación de un logro de K-Fitness. Vacía si no se conoce (no debería pasar: lo comprueba una prueba).
pub fn explain(id: &str, target: f64) -> String {
    let t = n(target);
    // Los primeros de cada serie, en singular.
    if target == 1.0 {
        let one = match series(id) {
            "km" => Some("Andar tu primer kilómetro, sumando paseos."),
            "correr" => Some("Correr tu primer kilómetro, sumando lo que corres."),
            "paradas" => Some("Llegar a la primera parada (un pueblo o un sitio) de una ruta del mapa."),
            "dias" => Some("Tu primer día con algún ejercicio apuntado."),
            "oms" => Some("Una semana con 150 minutos de ejercicio o más, lo mínimo que recomienda la OMS."),
            "plan-dias" => Some("Hacer un día todo lo que el plan tenía para ese día."),
            "semanas-perfectas" => Some("Una semana, ya acabada, sin fallar ningún día del plan ni gastar comodín."),
            "ejercicios" => Some("Terminar tu primer ejercicio de la tabla, con todas sus series."),
            "entero" => Some("Una semana trabajando las cuatro zonas: piernas, glúteos y espalda, brazos y pecho, y abdomen."),
            "record" => Some("Superar por primera vez tu mejor serie de un ejercicio: más repeticiones o más segundos que nunca."),
            "estirar" => Some("Terminar tu primera sesión de estiramientos."),
            "silla" => Some("Un día con 2 horas o más sentado al PC en el que ningún rato seguido pasa de una hora. Cuenta al acabar el día."),
            "pesadas" => Some("Pesarte por primera vez en la báscula."),
            "comida" => Some("Apuntar por primera vez algo de lo que comes."),
            "recetas" => Some("Marcar como cocinada tu primera receta del menú."),
            "vales" => Some("Disfrutar tu primer premio de la tienda, comprado con tus puntos."),
            "cheer" => Some("Mandar tu primer ánimo a alguien de tu gente."),
            "duel" => Some("Ganar un duelo semanal: andar más kilómetros que nadie del grupo, de lunes a domingo."),
            "road-met" => Some("Juntarte con alguien en el camino entre vuestras casas: cada uno sale de la suya y os encontráis por el medio."),
            _ => None,
        };
        if let Some(one) = one {
            return one.into();
        }
    }
    let s = match series(id) {
        "km" => format!("Andar {t} km en total, sumando todos tus paseos, en la cinta y fuera. Lo que corres también cuenta."),
        "paseo" => format!("Un solo paseo de {t} km o más, de una vez."),
        r if r.starts_with("ruta-") => "Llegar al final de esa ruta del mapa, sumando todo lo que andas en ella.".into(),
        "pasos-dia" => format!("{t} pasos o más en un mismo día. {PASOS}"),
        "pasos" => format!("{t} pasos sumando todos los días. {PASOS}"),
        "paseos" => format!("Hacer {t} paseos, de la distancia que sea."),
        "rato" => format!("Un paseo de {t} minutos o más, de una vez."),
        "ritmo" => format!("Un paseo de 10 minutos o más a una media de {t} km/h o más."),
        "cuesta" => "Un paseo de 20 minutos o más con la cinta al 5 % de inclinación o más.".into(),
        "andar-seguidos" => format!("Andar algo {t} días seguidos, sin saltarte ninguno."),
        "km-dia" => format!("Andar {t} km o más en un mismo día, sumando todos sus paseos."),
        "cinta-horas" => format!("{t} horas andando en la cinta, sumadas."),
        "correr" => format!("Correr {t} km en total."),
        "correr-rato" => format!("Correr {t} minutos o más de una vez."),
        "subida" => format!("Subir {t} metros de desnivel avanzando por las rutas del mapa, sumados."),
        "paradas" => format!("Llegar a {t} paradas (pueblos y sitios) de las rutas del mapa al ir avanzando."),
        "dias" => format!("{t} días con algún ejercicio apuntado, del tipo que sea. No hace falta que sean seguidos."),
        "seguidos" => format!("Hacer algún ejercicio, del tipo que sea, {t} días seguidos."),
        "racha" => format!("{t} semanas seguidas, de lunes a domingo, con al menos 3 días con ejercicio. Las semanas de viaje no la rompen."),
        "oms" => format!("{t} semanas con 150 minutos de ejercicio o más, lo mínimo que recomienda la OMS."),
        "plan-dias" => format!("{t} días en que haces todo lo que el plan tenía para ese día."),
        "semanas-perfectas" => format!("{t} semanas, ya acabadas, sin fallar ningún día del plan ni gastar comodín."),
        "sin-red" => format!("{t} semanas perfectas seguidas: sin fallar ningún día del plan ni gastar comodín."),
        "ejercicios" => format!("Terminar {t} ejercicios de la tabla. Cada ejercicio, con todas sus series, cuenta uno."),
        "reps" => format!("{t} repeticiones sumadas de los ejercicios que van por repeticiones."),
        "series" => format!("{t} series de ejercicios, sumadas."),
        "variedad" => format!("Hacer alguna vez {t} ejercicios distintos de la tabla."),
        "entero" => format!("{t} semanas trabajando las cuatro zonas: piernas, glúteos y espalda, brazos y pecho, y abdomen."),
        "record" => format!("Superar {t} veces tu mejor serie de un ejercicio: más repeticiones o más segundos que nunca."),
        "plancha" => format!("Aguantar la plancha {t} segundos seguidos en una serie."),
        "sentadillas" => format!("{t} sentadillas sumadas, con todas sus variantes."),
        "flexiones" => format!("{t} flexiones sumadas, con todas sus variantes (con las rodillas, en la pared…)."),
        "abdominales" => format!("{t} abdominales sumados, con todas sus variantes."),
        "bici" => format!("Pedalear {t} km en la bici, sumados."),
        "estirar" => format!("Terminar {t} sesiones de estiramientos."),
        "estirar-minutos" => format!("{t} minutos estirando, sumados de todas las sesiones."),
        "estirar-distintos" => format!("Hacer alguna vez {t} estiramientos distintos."),
        "estirar-despues" => format!("{t} días estirando después de hacer ejercicio ese mismo día."),
        "estirar-seguidos" => format!("Estirar {t} días seguidos."),
        "silla" => format!("{t} días con 2 horas o más sentado al PC en los que ningún rato seguido pasa de una hora. Cuenta al acabar el día."),
        "levantarse" => format!("Levantarte de la silla {t} veces: cada rato sentado que terminas cuenta una."),
        "pesadas" => format!("{t} días pesándote en la báscula."),
        "pesadas-seguidas" => format!("Pesarte {t} días seguidos."),
        "peso" => format!("{t} semanas en las que te pesas al menos una vez. No hace falta que sean seguidas."),
        "tension" => format!("{t} semanas en las que te tomas la tensión al menos una vez."),
        "cintura-semanas" => format!("{t} semanas en las que te mides la cintura al menos una vez."),
        "tomas" => format!("Tomarte la tensión {t} veces."),
        "kilos" => format!("Bajar {t} kg desde tu peso de la primera semana. Se mira la media de 7 días con 3 pesadas o más, no una pesada suelta, que sube y baja con el agua y la comida."),
        "imc" => format!("Que la media de una semana de tu peso dé un IMC por debajo de {}. Solo sale si empezaste por encima.", series_target(id)),
        "cintura" => format!("Bajar {t} cm de cintura desde tu primera medida."),
        "cintura-mitad" => "Que la cintura mida menos de la mitad de tu altura, buena señal para la salud. Solo sale si empezaste por encima.".into(),
        "comida" => format!("{t} días apuntando algo de lo que comes."),
        "comida-seguida" => format!("Apuntar lo que comes {t} días seguidos."),
        "recetas" => format!("Marcar como cocinadas {t} recetas del menú."),
        "vales" => format!("Disfrutar {t} premios de la tienda, comprados con tus puntos."),
        "premios-distintos" => format!("Disfrutar {t} premios distintos de la tienda."),
        "oferta" => "Comprar un premio de la tienda mientras está rebajado.".into(),
        "temporada" => "Comprar un premio de temporada, de los que solo salen en su época del año.".into(),
        "raro" => "Comprar un premio raro, de los que salen poco en la tienda.".into(),
        "comodin-comprado" => "Comprar un comodín en la tienda.".into(),
        "comodin-salva" => "Que un comodín comprado salve tu racha un día que fallas.".into(),
        "pal" => "Tener a alguien en tu grupo de «Juntos», compartiendo contigo.".into(),
        "cheer" => format!("Mandar {t} ánimos a tu gente."),
        "cheer-got" => "Que alguien de tu grupo te mande un ánimo.".into(),
        "both-route" => "Que tú y alguien de tu grupo terminéis la misma ruta del mapa, cada uno por su lado.".into(),
        "both-days" => format!("Que los dos hagáis ejercicio {t} días seguidos, los mismos días."),
        "duel" => format!("Ganar {t} duelos semanales: andar más kilómetros que nadie del grupo, de lunes a domingo."),
        "team" => format!("{t} km de rutas sumando lo tuyo y lo de toda tu gente."),
        "road-met" => format!("Juntarte con {t} personas en el camino entre vuestras casas: cada uno sale de la suya y os encontráis por el medio."),
        "road-back" => "Después de juntaros en vuestro camino, volver cada uno a su casa.".into(),
        "road-long" => format!("Juntaros en un camino entre vuestras casas de {t} km o más."),
        "todos" => "Conseguir todos los demás logros, menos los de tus rutas propias.".into(),
        s if s.starts_with("secreto-") => "Un logro secreto: no se ve qué es hasta que lo consigues.".into(),
        _ => String::new(),
    };
    s
}

/// La meta que va en el id, para los que no la llevan en `target` (los de una vez, como «imc-25»).
fn series_target(id: &str) -> String {
    id.rsplit_once('-').map_or(String::new(), |(_, t)| t.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_series() {
        assert_eq!((n(10000.0), n(1e6), n(21.1), n(500.0)), ("10.000".into(), "1.000.000".into(), "21,1".into(), "500".into()));
        assert_eq!((series("pasos-dia-5000"), series("paseo-21.1"), series("cuesta"), series("ruta-c-e3f7589cca")), ("pasos-dia", "paseo", "cuesta", "ruta-c-e3f7589cca"));
        assert!(explain("imc-25", 1.0).contains("de 25"));
        assert_eq!(explain("pesadas-1", 1.0), "Pesarte por primera vez en la báscula.");
    }
}
