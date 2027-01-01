//! Lieux que TARS connaît sans réseau. Coordonnées du centre, au centième de degré : assez pour arriver au-dessus.

use kerr_langue::Titre;
use kerr_mesures::math::{cos, hypot};

/// Nom français, nom anglais, longitude et latitude [°].
pub const LIEUX: [(&str, &str, f64, f64); 62] = [
    ("Toulon", "Toulon", 5.93, 43.12),
    ("Hyères", "Hyères", 6.13, 43.12),
    ("Marseille", "Marseille", 5.37, 43.30),
    ("Nice", "Nice", 7.27, 43.70),
    ("Paris", "Paris", 2.35, 48.86),
    ("Lyon", "Lyon", 4.84, 45.76),
    ("Bordeaux", "Bordeaux", -0.58, 44.84),
    ("Toulouse", "Toulouse", 1.44, 43.60),
    ("Brest", "Brest", -4.49, 48.39),
    ("Ajaccio", "Ajaccio", 8.74, 41.92),
    ("Chamonix", "Chamonix", 6.87, 45.92),
    ("Mont-Blanc", "Mont Blanc", 6.87, 45.83),
    ("Cervin", "Matterhorn", 7.66, 45.98),
    ("Genève", "Geneva", 6.14, 46.20),
    ("Luxembourg", "Luxembourg", 6.13, 49.61),
    ("Bruxelles", "Brussels", 4.35, 50.85),
    ("Londres", "London", -0.13, 51.51),
    ("Dublin", "Dublin", -6.26, 53.35),
    ("Madrid", "Madrid", -3.70, 40.42),
    ("Barcelone", "Barcelona", 2.17, 41.39),
    ("Lisbonne", "Lisbon", -9.14, 38.72),
    ("Gibraltar", "Gibraltar", -5.35, 36.14),
    ("Rome", "Rome", 12.50, 41.90),
    ("Venise", "Venice", 12.34, 45.44),
    ("Etna", "Etna", 14.99, 37.75),
    ("Berlin", "Berlin", 13.40, 52.52),
    ("Vienne", "Vienna", 16.37, 48.21),
    ("Athènes", "Athens", 23.73, 37.98),
    ("Istanbul", "Istanbul", 28.98, 41.01),
    ("Stockholm", "Stockholm", 18.07, 59.33),
    ("Reykjavik", "Reykjavik", -21.94, 64.15),
    ("Moscou", "Moscow", 37.62, 55.76),
    ("Le Caire", "Cairo", 31.24, 30.04),
    ("Dakar", "Dakar", -17.47, 14.69),
    ("Nairobi", "Nairobi", 36.82, -1.29),
    ("Kilimandjaro", "Kilimanjaro", 37.36, -3.07),
    ("Le Cap", "Cape Town", 18.42, -33.92),
    ("Dubaï", "Dubai", 55.27, 25.20),
    ("Bombay", "Mumbai", 72.88, 19.08),
    ("Everest", "Everest", 86.93, 27.99),
    ("Singapour", "Singapore", 103.82, 1.35),
    ("Hong Kong", "Hong Kong", 114.17, 22.32),
    ("Pékin", "Beijing", 116.41, 39.90),
    ("Séoul", "Seoul", 126.98, 37.57),
    ("Tokyo", "Tokyo", 139.69, 35.69),
    ("Mont Fuji", "Mount Fuji", 138.73, 35.36),
    ("Sydney", "Sydney", 151.21, -33.87),
    ("Auckland", "Auckland", 174.76, -36.85),
    ("Hawaï", "Hawaii", -155.58, 19.60),
    ("San Francisco", "San Francisco", -122.42, 37.77),
    ("Los Angeles", "Los Angeles", -118.24, 34.05),
    ("Grand Canyon", "Grand Canyon", -112.11, 36.11),
    ("New York", "New York", -74.01, 40.71),
    ("Cap Canaveral", "Cape Canaveral", -80.60, 28.39),
    ("Montréal", "Montreal", -73.57, 45.50),
    ("Mexico", "Mexico City", -99.13, 19.43),
    ("Rio", "Rio", -43.17, -22.91),
    ("Manaus", "Manaus", -60.02, -3.12),
    ("Kourou", "Kourou", -52.65, 5.16),
    ("Lima", "Lima", -77.04, -12.05),
    ("Buenos Aires", "Buenos Aires", -58.38, -34.60),
    ("Pôle Sud", "South Pole", 0.0, -90.0),
];

/// Corps d'une scène : leur nom dans le jeu, puis ceux qu'on leur donne.
pub const CORPS: [(&str, &str, &str); 3] = [
    ("kerr:terre", "Terre", "Earth"),
    ("kerr:lune", "Lune", "Moon"),
    ("kerr:soleil", "Soleil", "Sun"),
];

pub fn titre(fr: &str, en: &str) -> Titre {
    Titre::nouveau(fr, en)
}

/// Le lieu connu le plus proche, à moins de cinquante kilomètres.
pub fn proche(longitude: f64, latitude: f64) -> Option<Titre> {
    let km = |l: &(&str, &str, f64, f64)| {
        let est = (l.2 - longitude + 180.0).rem_euclid(360.0) - 180.0;
        111.2 * hypot(est * cos(latitude.to_radians()), l.3 - latitude)
    };
    let l = LIEUX.iter().min_by(|a, b| km(a).total_cmp(&km(b)))?;
    (km(l) < 50.0).then(|| titre(l.0, l.1))
}
