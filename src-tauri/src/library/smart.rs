//! Smart playlists: rules stored as JSON, turned into SQL with whitelisted columns only.
//! Values are always bound as parameters, never formatted into the query.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    /// "all" (AND) or "any" (OR)
    #[serde(rename = "match")]
    pub match_: String,
    pub rules: Vec<Rule>,
    /// "random" | "added" | "plays" | "title" | "artist" | "year"
    pub sort: String,
    pub limit: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub field: String,
    /// "contains" | "is" | "not" | "gt" | "lt" | "inLast" (days)
    pub op: String,
    pub value: serde_json::Value,
}

fn column(field: &str) -> Option<(&'static str, bool)> {
    // (SQL expression, is numeric)
    Some(match field {
        "title" => ("t.title", false),
        "artist" => ("t.artist", false),
        "album" => ("t.album", false),
        "genre" => ("t.genre", false),
        "codec" => ("t.codec", false),
        "year" => ("t.year", true),
        "duration" => ("t.duration", true),
        "plays" => ("(SELECT count(*) FROM plays p WHERE p.track_id = t.id)", true),
        "added" => ("t.added_at", true),
        "lastPlayed" => ("(SELECT max(played_at) FROM plays p WHERE p.track_id = t.id)", true),
        "favorite" => ("(f.track_id IS NOT NULL)", true),
        _ => return None,
    })
}

type Args = Vec<Box<dyn rusqlite::ToSql>>;

impl Rules {
    pub fn validate(&self) -> Result<(), String> {
        self.to_sql().map(|_| ())
    }

    /// Returns the SQL after `FROM tracks t LEFT JOIN favorites f ...` and its bound values.
    pub fn to_sql(&self) -> Result<(String, Args), String> {
        let joiner = match self.match_.as_str() {
            "all" => " AND ",
            "any" => " OR ",
            _ => return Err("« match » doit valoir all ou any".into()),
        };
        let mut args: Args = Vec::new();
        let mut parts = Vec::new();
        for r in &self.rules {
            let (col, numeric) = column(&r.field).ok_or_else(|| format!("Champ inconnu : {}", r.field))?;
            let mut bind = |v: Box<dyn rusqlite::ToSql>| {
                args.push(v);
                format!("?{}", args.len())
            };
            let num = || r.value.as_f64().ok_or_else(|| format!("Valeur numérique attendue pour {}", r.field));
            let text = || r.value.as_str().map(str::to_string).ok_or_else(|| format!("Texte attendu pour {}", r.field));
            let sql = match (r.op.as_str(), numeric) {
                ("contains", false) => format!("{col} LIKE {} COLLATE NOCASE", bind(Box::new(format!("%{}%", text()?)))),
                ("is", false) => format!("{col} = {} COLLATE NOCASE", bind(Box::new(text()?))),
                ("not", false) => format!("COALESCE({col}, '') <> {} COLLATE NOCASE", bind(Box::new(text()?))),
                ("is", true) => format!("{col} = {}", bind(Box::new(num()?))),
                ("not", true) => format!("{col} <> {}", bind(Box::new(num()?))),
                ("gt", true) => format!("{col} > {}", bind(Box::new(num()?))),
                ("lt", true) => format!("{col} < {}", bind(Box::new(num()?))),
                ("inLast", true) if matches!(r.field.as_str(), "added" | "lastPlayed") => {
                    let since = crate::db::now() - (num()? * 86_400.0) as i64;
                    format!("{col} >= {}", bind(Box::new(since)))
                }
                _ => return Err(format!("Opérateur « {} » impossible sur {}", r.op, r.field)),
            };
            parts.push(format!("({sql})"));
        }
        let cond = if parts.is_empty() { "1=1".to_string() } else { parts.join(joiner) };
        let order = match self.sort.as_str() {
            "random" => "random()",
            "added" => "t.added_at DESC",
            "plays" => "(SELECT count(*) FROM plays p WHERE p.track_id = t.id) DESC",
            "title" => "t.title COLLATE NOCASE",
            "artist" => "t.artist COLLATE NOCASE, t.album COLLATE NOCASE, t.track_no",
            "year" => "t.year DESC",
            _ => return Err("Tri inconnu".into()),
        };
        let limit = self.limit.unwrap_or(500).clamp(1, 10_000);
        Ok((format!("WHERE t.missing = 0 AND ({cond}) ORDER BY {order} LIMIT {limit}"), args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rules(v: serde_json::Value) -> Rules {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn builds_parameterised_sql() {
        let r = rules(json!({"match":"all","sort":"plays","limit":50,"rules":[
            {"field":"genre","op":"contains","value":"rock"},
            {"field":"year","op":"gt","value":1999},
            {"field":"added","op":"inLast","value":30}
        ]}));
        let (sql, args) = r.to_sql().unwrap();
        assert_eq!(args.len(), 3);
        assert!(sql.contains("t.genre LIKE ?1"));
        assert!(sql.contains("t.year > ?2"));
        assert!(sql.ends_with("LIMIT 50"));
        assert!(!sql.contains("rock"), "values must be bound, not formatted");
    }

    #[test]
    fn rejects_unknown_fields_and_bad_ops() {
        let bad_field = rules(
            json!({"match":"all","sort":"title","limit":null,"rules":[{"field":"path; DROP TABLE tracks","op":"is","value":"x"}]}),
        );
        assert!(bad_field.to_sql().is_err());
        let bad_op =
            rules(json!({"match":"all","sort":"title","limit":null,"rules":[{"field":"year","op":"contains","value":"x"}]}));
        assert!(bad_op.to_sql().is_err());
        let bad_sort = rules(json!({"match":"all","sort":"t.path","limit":null,"rules":[]}));
        assert!(bad_sort.to_sql().is_err());
    }

    #[test]
    fn sql_runs_against_the_schema() {
        let mut c = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&mut c).unwrap();
        let r = rules(json!({"match":"any","sort":"random","limit":10,"rules":[
            {"field":"artist","op":"is","value":"A"},{"field":"favorite","op":"is","value":1},
            {"field":"lastPlayed","op":"inLast","value":7},{"field":"plays","op":"gt","value":2}
        ]}));
        let (tail, args) = r.to_sql().unwrap();
        let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
        let sql = format!("SELECT {} {} {tail}", super::super::TRACK_COLS, super::super::TRACK_FROM);
        let mut st = c.prepare(&sql).unwrap();
        assert!(st.query(refs.as_slice()).unwrap().next().unwrap().is_none());
    }
}
