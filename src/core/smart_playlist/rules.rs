//! Les règles d'une playlist intelligente, et leur traduction en requête.
//!
//! # Pourquoi filtrer en base plutôt qu'en mémoire
//! Une règle porte sur toute la bibliothèque — quatorze mille morceaux ici.
//! Les charger pour les trier en mémoire coûterait des dizaines de mégaoctets
//! à chaque affichage, et interdirait de composer avec les tags, qui sont du
//! JSON qu'on ne veut pas analyser quatorze mille fois.
//!
//! # Toute valeur est liée, jamais recopiée
//! Le texte d'une règle vient de l'utilisateur, et les noms de tags viennent
//! des fichiers. Rien de tout cela n'entre dans le texte de la requête : la
//! requête ne contient que des `?`, et les valeurs partent à côté.

use crate::helper::error::app_error::ErrorCode;
use serde::{Deserialize, Serialize};

use super::field::{self, FieldKind};

/// Profondeur maximale des groupes imbriqués.
///
/// Un garde-fou, pas une limite de conception : trois niveaux couvrent tout ce
/// qui reste lisible dans une interface, et empêchent qu'un fichier de règles
/// forgé ne fasse récurser sans fin.
const MAX_DEPTH: usize = 3;

/// Nombre de règles au-delà duquel on refuse.
///
/// Là encore un garde-fou : une requête à mille conditions ne vient pas d'un
/// utilisateur qui compose une playlist.
const MAX_RULES: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Match {
    /// Toutes les conditions doivent être vraies.
    All,
    /// Au moins une condition doit l'être.
    Any,
}

/// Une condition, ou un groupe de conditions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Node {
    Group(Group),
    Rule(Rule),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    #[serde(rename = "match")]
    pub match_mode: Match,
    pub rules: Vec<Node>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub field: String,
    pub op: Op,
    /// Absente pour les opérateurs qui n'en veulent pas — « est vide », par
    /// exemple. `Value::Pair` sert l'intervalle.
    #[serde(default)]
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Text(String),
    Number(f64),
    Pair(f64, f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    // Texte
    Contains,
    NotContains,
    Is,
    IsNot,
    StartsWith,
    EndsWith,
    IsEmpty,
    IsNotEmpty,
    // Nombre
    Eq,
    Neq,
    Gt,
    Gte,
    Lt,
    Lte,
    Between,
    // Date
    Before,
    After,
    /// « au cours des N derniers jours »
    InLast,
    /// « pas au cours des N derniers jours » — inclut ce qui n'a jamais servi.
    NotInLast,
    // Booléen
    IsTrue,
    IsFalse,
    /// « fait partie des N plus écoutés », sur la valeur du champ.
    ///
    /// Le seul opérateur qui ne compare pas une piste à une valeur, mais la
    /// situe dans un classement calculé sur toute la bibliothèque. C'est ce qui
    /// permet « les styles les plus écoutés » : on ne peut pas les nommer à
    /// l'avance, ils changent à mesure qu'on écoute.
    InTopPlayed,
}

impl Op {
    /// Opérateurs qui ont un sens pour une nature de champ.
    pub fn for_kind(kind: FieldKind) -> &'static [Op] {
        use Op::*;
        match kind {
            FieldKind::Text => &[
                Contains, NotContains, Is, IsNot, StartsWith, EndsWith, IsEmpty, IsNotEmpty,
                InTopPlayed,
            ],
            FieldKind::Number => &[Eq, Neq, Gt, Gte, Lt, Lte, Between, IsEmpty, IsNotEmpty],
            FieldKind::Date => &[Before, After, InLast, NotInLast, IsEmpty, IsNotEmpty],
            FieldKind::Bool => &[IsTrue, IsFalse],
            FieldKind::Year => &[
                Is, IsNot, Gt, Gte, Lt, Lte, Between, Contains, NotContains, StartsWith, EndsWith,
                IsEmpty, IsNotEmpty, InTopPlayed,
            ],
        }
    }

    pub fn label(self) -> &'static str {
        use Op::*;
        match self {
            Contains => "contient",
            NotContains => "ne contient pas",
            Is => "est",
            IsNot => "n'est pas",
            StartsWith => "commence par",
            EndsWith => "finit par",
            IsEmpty => "est vide",
            IsNotEmpty => "n'est pas vide",
            Eq => "égal à",
            Neq => "différent de",
            Gt => "supérieur à",
            Gte => "au moins",
            Lt => "inférieur à",
            Lte => "au plus",
            Between => "entre",
            Before => "avant le",
            After => "après le",
            InLast => "dans les N derniers jours",
            NotInLast => "pas depuis N jours",
            IsTrue => "est vrai",
            IsFalse => "est faux",
            InTopPlayed => "parmi les N plus écoutés",
        }
    }
}

/// Le tri et la coupe d'une playlist intelligente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Limit {
    pub count: Option<i64>,
    /// Clé de champ, ou `random`.
    pub sort: Option<String>,
    #[serde(default)]
    pub desc: bool,
}

/// La définition complète, telle qu'elle est enregistrée.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartRules {
    #[serde(flatten)]
    pub root: Group,
    #[serde(default)]
    pub limit: Option<Limit>,
}

/// Une requête prête à exécuter : le texte, et les valeurs à lier dans l'ordre.
#[derive(Debug)]
pub struct BuiltQuery {
    pub sql: String,
    pub binds: Vec<Bind>,
}

/// Une valeur liée. Le type compte : SQLite compare un texte et un nombre
/// différemment, et lier « 4 » là où on attend 4 fausserait la comparaison.
#[derive(Debug, Clone, PartialEq)]
pub enum Bind {
    Text(String),
    Number(f64),
}

/// Construit la clause `WHERE` correspondant aux règles.
///
/// Rend une erreur explicite plutôt qu'un filtre approximatif : une règle qu'on
/// ne sait pas traduire doit se voir, pas se taire.
pub fn build_where(rules: &SmartRules) -> Result<BuiltQuery, String> {
    let total = count_rules(&rules.root);
    if total > MAX_RULES {
        return Err(ErrorCode::TooManyRules.legacy().to_string());
    }

    let mut binds = Vec::new();
    let sql = group_sql(&rules.root, &mut binds, 0)?;
    Ok(BuiltQuery { sql, binds })
}

fn count_rules(group: &Group) -> usize {
    group
        .rules
        .iter()
        .map(|n| match n {
            Node::Rule(_) => 1,
            Node::Group(g) => count_rules(g),
        })
        .sum()
}

fn group_sql(group: &Group, binds: &mut Vec<Bind>, depth: usize) -> Result<String, String> {
    if depth > MAX_DEPTH {
        return Err(ErrorCode::RulesTooDeep.legacy().to_string());
    }

    // Un groupe vide ne filtre rien. `1=1` plutôt qu'une chaîne vide : la
    // requête reste valide sans que l'appelant ait à traiter ce cas à part.
    if group.rules.is_empty() {
        return Ok("1=1".to_string());
    }

    let linking = match group.match_mode {
        Match::All => " AND ",
        Match::Any => " OR ",
    };

    let tracks: Result<Vec<String>, String> = group
        .rules
        .iter()
        .map(|n| match n {
            Node::Rule(r) => rule_sql(r, binds),
            Node::Group(g) => group_sql(g, binds, depth + 1),
        })
        .collect();

    Ok(format!("({})", tracks?.join(linking)))
}

fn text_value(value: &Option<Value>) -> Result<String, String> {
    match value {
        Some(Value::Text(s)) => Ok(s.clone()),
        Some(Value::Number(n)) => Ok(n.to_string()),
        _ => Err(ErrorCode::RuleNeedsValue.legacy().to_string()),
    }
}

fn number_value(value: &Option<Value>) -> Result<f64, String> {
    match value {
        Some(Value::Number(n)) => Ok(*n),
        // Une saisie numérique arrive parfois en texte depuis l'interface.
        // L'accepter évite de renvoyer une erreur pour un « 4 » parfaitement
        // clair.
        Some(Value::Text(s)) => s
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .map_err(|_| ErrorCode::RuleNeedsNumber.legacy().to_string()),
        _ => Err(ErrorCode::RuleNeedsNumber.legacy().to_string()),
    }
}

fn rule_sql(rule: &Rule, binds: &mut Vec<Bind>) -> Result<String, String> {
    let field = field::resolve(&rule.field)
        .ok_or_else(|| format!("unknown field: {}", rule.field))?;
    let mut values = Vec::new();
    let sql = rule_body(rule, &field.sql, &mut values)?;

    // Le tag se lie une fois par apparition de l'expression, AVANT les valeurs : c'est
    // l'ordre des `?`, et l'inverser ferait chercher le tag nommé « 4 ».
    if let Some(name) = field.bind {
        let times = sql.matches(field.sql.as_str()).count();
        binds.extend(std::iter::repeat_n(Bind::Text(name), times));
    }
    binds.extend(values);
    Ok(sql)
}

/// La condition d'une règle sur l'expression `e` ; toute apparition de `e` précède les `?` des valeurs.
fn rule_body(rule: &Rule, e: &str, binds: &mut Vec<Bind>) -> Result<String, String> {
    use Op::*;
    let e = if rule.field == "year" && matches!(rule.op, Eq | Neq | Gt | Gte | Lt | Lte | Between) { field::YEAR_NUMBER } else { e };

    let sql = match rule.op {
        // ── Texte ──
        // `LIKE` est insensible à la casse en SQLite pour l'ASCII ; le `LOWER`
        // des deux côtés étend ça aux accents des tags français.
        Contains | NotContains | StartsWith | EndsWith | Is | IsNot => {
            let v = text_value(&rule.value)?;
            let pattern = match rule.op {
                Contains | NotContains => format!("%{}%", escape_like(&v)),
                StartsWith => format!("{}%", escape_like(&v)),
                EndsWith => format!("%{}", escape_like(&v)),
                _ => escape_like(&v),
            };
            binds.push(Bind::Text(pattern.to_lowercase()));
            let negation = matches!(rule.op, NotContains | IsNot);
            // « Genre est Jazz » : l'un des genres du tag, découpé comme la page Genres.
            if rule.field == "genre" && matches!(rule.op, Is | IsNot) {
                return Ok(format!(
                    "{}EXISTS (SELECT 1 FROM library_track_genres g WHERE g.track_id = lt.id AND LOWER(g.name) LIKE ? ESCAPE '\\')",
                    if negation { "NOT " } else { "" }
                ));
            }
            // Un champ NULL ne « contient » rien, mais il « ne contient pas » —
            // sans le COALESCE, la négation laisserait filer les NULL.
            format!(
                "LOWER(COALESCE({e}, '')) {}LIKE ? ESCAPE '\\'",
                if negation { "NOT " } else { "" }
            )
        }
        IsEmpty => format!("({e} IS NULL OR TRIM(CAST({e} AS TEXT)) = '')"),
        IsNotEmpty => format!("({e} IS NOT NULL AND TRIM(CAST({e} AS TEXT)) <> '')"),

        // ── Nombre ──
        Eq | Neq | Gt | Gte | Lt | Lte => {
            let n = number_value(&rule.value)?;
            binds.push(Bind::Number(n));
            let sign = match rule.op {
                Eq => "=",
                Neq => "<>",
                Gt => ">",
                Gte => ">=",
                Lt => "<",
                _ => "<=",
            };
            // `CAST` parce qu'un champ de tag est du texte : sans lui, « année
            // supérieure à 1990 » comparerait des chaînes.
            format!("CAST({e} AS REAL) {sign} ?")
        }
        Between => {
            let (low, high) = match &rule.value {
                Some(Value::Pair(a, b)) => (*a, *b),
                _ => return Err(ErrorCode::RuleNeedsTwoValues.legacy().to_string()),
            };
            // Bornes remises dans l'ordre : saisir 10 puis 2 est une maladresse,
            // pas une demande de résultat vide.
            let (low, high) = if low <= high { (low, high) } else { (high, low) };
            binds.push(Bind::Number(low));
            binds.push(Bind::Number(high));
            format!("CAST({e} AS REAL) BETWEEN ? AND ?")
        }

        // ── Date ──
        Before | After => {
            let v = text_value(&rule.value)?;
            binds.push(Bind::Text(v));
            let sign = if rule.op == Before { "<" } else { ">" };
            format!("({e} IS NOT NULL AND {e} {sign} ?)")
        }
        InLast => {
            let days = number_value(&rule.value)?;
            binds.push(Bind::Number(days));
            format!("({e} IS NOT NULL AND {e} >= datetime('now', '-' || ? || ' days'))")
        }
        NotInLast => {
            let days = number_value(&rule.value)?;
            binds.push(Bind::Number(days));
            // Le NULL est inclus volontairement : « pas écouté depuis trente
            // jours » doit ramener ce qui ne l'a jamais été. C'est la lecture
            // qu'on attend, et l'autre ne sert à rien.
            format!("({e} IS NULL OR {e} < datetime('now', '-' || ? || ' days'))")
        }

        // ── Booléen ──
        IsTrue => format!("COALESCE({e}, 0) = 1"),
        IsFalse => format!("COALESCE({e}, 0) = 0"),

        // ── Classement ──
        //
        // « Les styles les plus écoutés » ne se nomment pas à l'avance : ils
        // changent à mesure qu'on écoute. La condition ne compare donc pas une
        // valeur, elle interroge un classement recalculé à chaque évaluation.
        //
        // On somme les écoutes **par valeur du champ** — toutes les pistes d'un
        // genre, pas seulement la plus jouée — puis on garde les N premières.
        // C'est ce qui distingue « les genres les plus écoutés » de « les genres
        // qui contiennent le morceau le plus écouté ».
        InTopPlayed => {
            let n = number_value(&rule.value)?;
            if n < 1.0 {
                return Err(ErrorCode::RankNeedsOne.legacy().to_string());
            }

            // L'expression du champ est nommée `v` dans la sous-requête, et
            // c'est cet alias qu'on filtre, groupe et trie. Sans lui, elle
            // serait recopiée cinq fois — et un champ de tag porte un `?`, donc
            // il faudrait cinq liaisons. Elle paraît deux fois : deux liaisons.
            binds.push(Bind::Number(n));

            format!(
                "{e} IN (\
                   SELECT v FROM (\
                     SELECT {e} AS v, SUM(COALESCE(lt.play_count, 0)) AS ecoutes \
                     {from} \
                     GROUP BY v \
                     HAVING v IS NOT NULL AND TRIM(CAST(v AS TEXT)) <> '' \
                     ORDER BY ecoutes DESC \
                     LIMIT ?\
                   )\
                 )",
                e = e,
                from = field::TRACK_FROM,
            )
        }
    };

    Ok(sql)
}

/// Neutralise les jokers de `LIKE` dans une valeur saisie.
///
/// Sans ça, chercher un titre contenant « 100% » ramènerait tout : `%` est le
/// joker de `LIKE`, et l'utilisateur ne le sait pas.
fn escape_like(v: &str) -> String {
    v.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// Ordre « au hasard » fixé par une graine : le `rowid` du morceau (`lt.id` est du
/// texte) mélangé (xor, puis deux tours multiplication et décalage, modulo 2³¹ pour
/// rester en entiers SQLite), puis `lt.id` pour départager. Même graine, même ordre.
fn drawn_order(seed: u32) -> String {
    const MOD: i64 = 1 << 31;
    let seed = i64::from(seed) % MOD;
    let xor = |a: &str, b: &str| format!("(({a}) | ({b})) - (({a}) & ({b}))");
    let mixed = xor("lt.rowid", &seed.to_string());
    let round1 = format!("(({mixed}) * 1103515245 + 12345) % {MOD}");
    let shift1 = xor(&round1, &format!("({round1}) >> 16"));
    let round2 = format!("(({shift1}) * 69069 + 1) % {MOD}");
    let shift2 = xor(&round2, &format!("({round2}) >> 15"));
    format!(" ORDER BY {shift2}, lt.id")
}

/// Construit la clause `ORDER BY` et la coupe ; `seed` : le tirage d'un tri au hasard.
///
/// Rendue à part : elle se place après le `WHERE` dans la requête, et ses
/// valeurs liées doivent suivre les siennes.
pub fn build_order(limit: &Option<Limit>, seed: u32) -> Result<(String, Vec<Bind>), String> {
    let Some(limit) = limit else {
        return Ok((String::new(), Vec::new()));
    };

    let mut binds = Vec::new();
    let mut output = String::new();

    if let Some(key) = limit.sort.as_deref() {
        if key == "random" {
            // Le tirage reste le même d'une ouverture à l'autre ; « Nouveau tirage » change la graine.
            output.push_str(&drawn_order(seed));
        } else {
            let field = field::resolve(key)
                .ok_or_else(|| format!("unknown sort field: {key}"))?;
            // L'expression paraît deux fois : son tag se lie deux fois.
            if let Some(name) = field.bind {
                binds.extend([Bind::Text(name.clone()), Bind::Text(name)]);
            }
            // Les vides en dernier quel que soit le sens : c'est ce qu'on veut
            // en triant, et l'inverse n'apprend rien.
            output.push_str(&format!(
                " ORDER BY ({} IS NULL), {} {}",
                field.sql,
                field.sql,
                if limit.desc { "DESC" } else { "ASC" }
            ));
        }
    }

    if let Some(n) = limit.count {
        if n > 0 {
            output.push_str(&format!(" LIMIT {n}"));
        }
    }

    Ok((output, binds))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rule(field: &str, op: Op, value: Option<Value>) -> Node {
        Node::Rule(Rule {
            field: field.to_string(),
            op,
            value,
        })
    }

    fn root_rules(mode: Match, rules: Vec<Node>) -> SmartRules {
        SmartRules {
            root: Group {
                match_mode: mode,
                rules,
            },
            limit: None,
        }
    }

    #[test]
    fn a_text_rule_binds_its_pattern() {
        let r = root_rules(
            Match::All,
            vec![make_rule("artist", Op::Contains, Some(Value::Text("Nirvana".into())))],
        );
        let q = build_where(&r).unwrap();
        assert!(q.sql.contains("LIKE ?"), "sql : {}", q.sql);
        assert_eq!(q.binds, vec![Bind::Text("%nirvana%".into())]);
        // La valeur ne doit jamais apparaître dans le texte de la requête.
        assert!(!q.sql.to_lowercase().contains("nirvana"));
    }

    #[test]
    fn typed_wildcards_are_neutralised() {
        // Chercher « 100% » ne doit pas tout ramener.
        let r = root_rules(
            Match::All,
            vec![make_rule("title", Op::Contains, Some(Value::Text("100%".into())))],
        );
        let q = build_where(&r).unwrap();
        assert_eq!(q.binds, vec![Bind::Text("%100\\%%".into())]);
    }

    #[test]
    fn negation_does_not_let_empties_through() {
        // Un champ NULL « ne contient pas » : sans COALESCE, SQLite rendrait
        // NULL, donc faux, et la règle raterait ces lignes.
        let r = root_rules(
            Match::All,
            vec![make_rule("genre", Op::NotContains, Some(Value::Text("rap".into())))],
        );
        let q = build_where(&r).unwrap();
        assert!(q.sql.contains("COALESCE"), "sql : {}", q.sql);
        assert!(q.sql.contains("NOT LIKE"), "sql : {}", q.sql);
    }

    #[test]
    fn a_range_puts_its_bounds_in_order() {
        let r = root_rules(
            Match::All,
            vec![make_rule("rating", Op::Between, Some(Value::Pair(5.0, 2.0)))],
        );
        let q = build_where(&r).unwrap();
        assert_eq!(q.binds, vec![Bind::Number(2.0), Bind::Number(5.0)]);
    }

    #[test]
    fn a_number_typed_as_text_is_accepted() {
        let r = root_rules(
            Match::All,
            vec![make_rule("rating", Op::Gte, Some(Value::Text("4".into())))],
        );
        let q = build_where(&r).unwrap();
        assert_eq!(q.binds, vec![Bind::Number(4.0)]);
    }

    #[test]
    fn an_unreadable_number_is_refused_clearly() {
        let r = root_rules(
            Match::All,
            vec![make_rule("rating", Op::Gte, Some(Value::Text("beaucoup".into())))],
        );
        let err = build_where(&r).unwrap_err();
        assert_eq!(err, ErrorCode::RuleNeedsNumber.legacy());
    }

    #[test]
    fn not_played_since_includes_never_played() {
        let r = root_rules(
            Match::All,
            vec![make_rule("last_played_at", Op::NotInLast, Some(Value::Number(30.0)))],
        );
        let q = build_where(&r).unwrap();
        assert!(q.sql.contains("IS NULL"), "sql : {}", q.sql);
    }

    #[test]
    fn the_tag_is_bound_before_the_value() {
        // L'ordre des liaisons suit l'ordre des `?` dans le texte. L'inverser
        // ferait chercher le tag nommé « Sub Pop ».
        let r = root_rules(
            Match::All,
            vec![make_rule(
                "tag:custom:Label",
                Op::Is,
                Some(Value::Text("Sub Pop".into())),
            )],
        );
        let q = build_where(&r).unwrap();
        assert_eq!(
            q.binds,
            vec![Bind::Text("LABEL".into()), Bind::Text("sub pop".into())]
        );
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let r = root_rules(
            Match::All,
            vec![make_rule("lt.title; DROP TABLE x", Op::Is, Some(Value::Text("a".into())))],
        );
        assert!(build_where(&r).unwrap_err().contains("unknown field"));
    }

    #[test]
    fn groups_nest_with_their_joiners() {
        let r = SmartRules {
            root: Group {
                match_mode: Match::All,
                rules: vec![
                    make_rule("artist", Op::Is, Some(Value::Text("A".into()))),
                    Node::Group(Group {
                        match_mode: Match::Any,
                        rules: vec![
                            make_rule("genre", Op::Is, Some(Value::Text("Rock".into()))),
                            make_rule("genre", Op::Is, Some(Value::Text("Grunge".into()))),
                        ],
                    }),
                ],
            },
            limit: None,
        };
        let q = build_where(&r).unwrap();
        assert!(q.sql.contains(" AND "), "sql : {}", q.sql);
        assert!(q.sql.contains(" OR "), "sql : {}", q.sql);
        assert_eq!(q.binds.len(), 3);
    }

    #[test]
    fn an_empty_group_filters_nothing() {
        let q = build_where(&root_rules(Match::All, vec![])).unwrap();
        // Une condition atomique, sans parenthèses : elle ne peut pas être
        // recoupée par la précédence d'un liant parent.
        assert_eq!(q.sql, "1=1");
        assert!(q.binds.is_empty());
    }

    #[test]
    fn endless_nesting_is_refused() {
        // Un fichier de règles forgé ne doit pas faire récurser indéfiniment.
        let mut node = Group {
            match_mode: Match::All,
            rules: vec![make_rule("title", Op::IsNotEmpty, None)],
        };
        for _ in 0..(MAX_DEPTH + 2) {
            node = Group {
                match_mode: Match::All,
                rules: vec![Node::Group(node)],
            };
        }
        let r = SmartRules {
            root: node,
            limit: None,
        };
        assert_eq!(build_where(&r).unwrap_err(), ErrorCode::RulesTooDeep.legacy());
    }

    #[test]
    fn random_sort_is_recognised() {
        let (sql, binds) = build_order(&Some(Limit {
            count: Some(50),
            sort: Some("random".into()),
            desc: false,
        }), 7)
        .unwrap();
        assert!(sql.contains("ORDER BY") && !sql.contains("RANDOM()"));
        assert!(sql.contains("LIMIT 50"));
        assert!(binds.is_empty());
    }

    #[test]
    fn an_unknown_sort_field_is_refused() {
        let err = build_order(&Some(Limit {
            count: None,
            sort: Some("; DROP TABLE x".into()),
            desc: false,
        }), 0)
        .unwrap_err();
        assert!(err.contains("unknown sort field"), "message : {err}");
    }

    #[test]
    fn the_limit_ignores_an_absurd_number() {
        // Une limite négative ne doit pas produire un `LIMIT -3` silencieux.
        let (sql, _) = build_order(&Some(Limit {
            count: Some(-3),
            sort: None,
            desc: false,
        }), 0)
        .unwrap();
        assert!(!sql.contains("LIMIT"), "sql : {sql}");
    }

    #[test]
    fn rules_read_back_after_serialisation() {
        // Elles sont enregistrées en JSON dans la base : ce qui s'écrit doit se
        // relire à l'identique, sans quoi une playlist deviendrait illisible.
        let r = SmartRules {
            root: Group {
                match_mode: Match::Any,
                rules: vec![
                    make_rule("rating", Op::Gte, Some(Value::Number(4.0))),
                    make_rule("tag:custom:Label", Op::Is, Some(Value::Text("Sub Pop".into()))),
                    make_rule("last_played_at", Op::NotInLast, Some(Value::Number(30.0))),
                ],
            },
            limit: Some(Limit {
                count: Some(25),
                sort: Some("random".into()),
                desc: false,
            }),
        };
        let json = serde_json::to_string(&r).unwrap();
        let reread: SmartRules = serde_json::from_str(&json).unwrap();
        let a = build_where(&r).unwrap();
        let b = build_where(&reread).unwrap();
        assert_eq!(a.sql, b.sql);
        assert_eq!(a.binds, b.binds);
    }
}

#[cfg(test)]
mod tests_reread {
    use super::*;

    /// Les règles telles qu'elles sont réellement écrites en base.
    ///
    /// Copiées d'une playlist créée par l'interface, pas construites à la main :
    /// c'est la forme qu'il faut savoir relire pour rouvrir une playlist, et
    /// une structure fabriquée en test ne prouverait rien sur celle-là.
    const SAVED: &str = r#"{
        "match": "all",
        "rules": [{ "field": "created_at", "op": "in_last", "value": 30.0 }],
        "limit": { "count": null, "sort": "created_at", "desc": true }
    }"#;

    #[test]
    fn rules_written_by_the_ui_read_back() {
        let r: SmartRules = serde_json::from_str(SAVED).expect("relecture");
        assert_eq!(r.root.match_mode, Match::All);
        assert_eq!(r.root.rules.len(), 1);

        let Node::Rule(rule) = &r.root.rules[0] else {
            panic!("une condition, pas un groupe");
        };
        assert_eq!(rule.field, "created_at");
        assert_eq!(rule.op, Op::InLast);

        let limite = r.limit.as_ref().expect("coupe");
        assert!(limite.count.is_none());
        assert_eq!(limite.sort.as_deref(), Some("created_at"));
        assert!(limite.desc);

        // Et elles doivent rester traduisibles.
        build_where(&r).expect("filtre");
        build_order(&r.limit, 0).expect("tri");
    }

    #[test]
    fn a_whole_value_without_decimals_reads_back_too() {
        // L'interface envoie parfois `4` et parfois `4.0` selon qu'elle vient
        // d'une saisie ou d'une recette. Les deux doivent passer.
        for raw in [
            r#"{"match":"all","rules":[{"field":"rating","op":"gte","value":4}]}"#,
            r#"{"match":"all","rules":[{"field":"rating","op":"gte","value":4.0}]}"#,
            r#"{"match":"all","rules":[{"field":"rating","op":"gte","value":"4"}]}"#,
        ] {
            let r: SmartRules = serde_json::from_str(raw).unwrap_or_else(|e| {
                panic!("relecture de {raw} : {e}");
            });
            let q = build_where(&r).expect("filtre");
            assert_eq!(q.binds, vec![Bind::Number(4.0)], "pour {raw}");
        }
    }

    #[test]
    fn rules_without_limit_read_back() {
        // `limit` est facultatif : une playlist enregistrée sans coupe ne doit
        // pas devenir illisible.
        let r: SmartRules =
            serde_json::from_str(r#"{"match":"any","rules":[]}"#).expect("relecture");
        assert!(r.limit.is_none());
        assert_eq!(r.root.match_mode, Match::Any);
    }
}

#[cfg(test)]
mod tests_interface_load {
    use super::*;

    /// Le corps exact que l'interface envoie à `count_smart_playlist`.
    ///
    /// La saisie passe par un champ de texte : la valeur part donc en chaîne,
    /// et `limit` est explicitement nul pour que le comptage ignore la coupe.
    #[test]
    fn the_play_count_load_translates_correctly() {
        let raw = r#"{
            "match": "all",
            "rules": [{ "field": "play_count", "op": "gt", "value": "1" }],
            "limit": null
        }"#;

        let r: SmartRules = serde_json::from_str(raw).expect("relecture");
        let q = build_where(&r).expect("filtre");

        assert!(q.sql.contains("lt.play_count"), "sql : {}", q.sql);
        assert!(q.sql.contains('>'), "sql : {}", q.sql);
        assert_eq!(q.binds, vec![Bind::Number(1.0)]);
    }

    #[test]
    fn the_most_played_recipe_translates_correctly() {
        // Telle que le fichier de recettes la définit : la valeur y est un
        // nombre, pas une chaîne.
        let raw = r#"{
            "match": "all",
            "rules": [{ "field": "play_count", "op": "gt", "value": 0 }],
            "limit": { "count": 100, "sort": "play_count", "desc": true }
        }"#;

        let r: SmartRules = serde_json::from_str(raw).expect("relecture");
        let q = build_where(&r).expect("filtre");
        assert_eq!(q.binds, vec![Bind::Number(0.0)]);

        let (order, _) = build_order(&r.limit, 0).expect("tri");
        assert!(order.contains("DESC"), "ordre : {order}");
        assert!(order.contains("LIMIT 100"), "ordre : {order}");
    }
}
