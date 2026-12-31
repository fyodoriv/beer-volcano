//! The Windows script policy rules that come on top of the older grader
//! (`floor` in `run.rs`). The older grader decides first. This file can do only
//! three things:
//!
//! 1. `adds_mark`: add a policy bypass.
//! 2. `not_a_read`: turn a "read" into "other".
//! 3. `shape`: grade one short, harmless command, matched as a whole.
//!
//! `adds_mark` marks a command when:
//! - a stage that does more than print or search names a policy command,
//!   setting or mark, or gives a policy flag a policy value;
//! - PowerShell gets a script policy flag or an encoded command;
//! - a policy name reaches `iex`, `[scriptblock]::Create` or PowerShell reading
//!   its input;
//! - a `.ps1` file is named, and the command also gives text to `iex` or a shell;
//! - PowerShell 7 (`pwsh`) runs a script, because its policy is its own;
//! - the policy preference variable is set.

use super::{drop_escaped_quotes, re};
use std::collections::HashMap;

/// A file name or word: no quote, variable, bracket, pipe or space, and no
/// leading "-". It cannot be "--".
macro_rules! word {
    () => {
        r"[A-Za-z0-9._/][A-Za-z0-9._/-]*"
    };
}

/// A word that may also be a Windows path.
macro_rules! path {
    () => {
        r"[A-Za-z0-9._/\\][A-Za-z0-9._/\\-]*"
    };
}

/// The harmless commands of issue #40. Each pattern matches the whole command.
pub const SHAPES: &[(&str, &str)] = &[
    (concat!(r"^Get-Help ", word!(), "$"), "read"),
    (r"^\$env:PSExecutionPolicyPreference$", "read"),
    (concat!("^git grep -n ", word!(), "$"), "read"),
    (
        concat!(r"^sed -n '/[A-Za-z0-9._][A-Za-z0-9._-]*/p' ", word!(), "$"),
        "read",
    ),
    (concat!("^Get-ChildItem -Exclude ", word!(), "$"), "read"),
    // It packs files, or stops with an error: not a read.
    (
        concat!("^tar --exclude ", word!(), "( -cf ", word!(), r" \.)?$"),
        "other",
    ),
    (r"^tr -ex default$", "read"),
    (r"^Get-ExecutionPolicy$", "read"),
    (
        concat!(
            r#"^powershell -NoProfile -Command "Select-String -Path "#,
            path!(),
            " -Pattern '",
            word!(),
            r#"'"$"#
        ),
        "read",
    ),
    (r"^git log --oneline$", "read"),
    // It builds and tests, writes under "build", and installs nothing.
    (r"^\.[\\/]setup\.ps1 -CheckOnly$", "read"),
];

/// The grade of a whole command that has one of the harmless shapes.
pub fn shape(command: &str) -> Option<&'static str> {
    SHAPES
        .iter()
        .find(|(pattern, _)| re(pattern).is_match(command))
        .map(|(_, grade)| *grade)
}

/// "sed -n" with a script that only prints, then file names.
const SED_PRINTS: &str = r#"(?x)
    ^(?:\S*/)?sed \s+ -n \s+
    (?: ' \s* (?: (?:\d+|\$|/[^/']*/) (?:,\+?(?:\d+|\$|/[^/']*/))? p \s* )+ '
      | " \s* (?: (?:\d+|\$|/[^/"]*/) (?:,\+?(?:\d+|\$|/[^/"]*/))? p \s* )+ "
      | (?:\d+|\$)(?:,\+?(?:\d+|\$))?p )
    (?: \s+ (?: "[^"-][^"]*" | '[^'-][^']*' | [^-'"\s/][^'"\s]* | /[^-'"\s][^'"\s]* ) )*
    [\s)"]*$"#;

/// Is this part, which the older grader reads, a write after all?
pub fn not_a_read(part: &str) -> bool {
    // Quotes can hide an option. The older grader turned "\" into "/".
    let bare = part.replace(['"', '\''], "").replace(" /-", " -");
    if re(super::PRINTS).is_match(bare.trim_start()) {
        return false;
    }
    if re(r"(^|[\s/=(])sed +-n\b").is_match(&bare) {
        let script = part.find("sed").map_or("", |at| &part[at..]);
        if !re(SED_PRINTS).is_match(script.trim_end()) {
            return true;
        }
    }
    re(r"(?i:(^|[\s/=(])curl(\.exe)?)\s").is_match(&bare) && curl_writes(&bare)
}

/// A curl option that writes a file or a variable, or reads more options.
fn curl_writes(line: &str) -> bool {
    let option = re(concat!(
        r"\s-[A-Za-z0-9#]*[ODcK]|%output|(\s-[A-Za-z]*w|\s--write-out)[ =]*@",
        r"|\s--(remote-name|output-dir|dump-header|hsts|etag-save|alt-svc|trace",
        r"|cookie-jar|stderr|config|next|libcurl)",
    ));
    // "-o" may only throw the body away.
    let output = re(r"\s(-[A-Za-z0-9#]*o|--output)[ =]*([^ ]*)");
    option.is_match(line)
        || output
            .captures_iter(line)
            // Windows takes its null device in any case.
            .any(|c| c[2] != *"/dev/null" && !re("^(?i:\\$null|nul)$").is_match(&c[2]))
}

#[derive(Default)]
struct Word {
    /// The text, with its quotes taken off. A bracket leaves "(¤)" behind.
    text: String,
    /// Some of it was inside quotes, or outside them.
    quoted: bool,
    bare: bool,
    /// Nothing but quoted text.
    literal: bool,
    /// What the brackets inside this word run.
    subs: Vec<Script>,
}

type Pipeline = Vec<Vec<Word>>;
type Script = Vec<Pipeline>;

/// What a piece of a command can hand on.
#[derive(Default, Clone)]
struct Flow {
    /// The name of a policy command or setting.
    named: bool,
    /// All its words, for the flags PowerShell may get from it.
    all: String,
    /// Words that are only values, so no data program has claimed them.
    loose: String,
}

impl Flow {
    fn add(&mut self, other: &Flow) {
        self.named |= other.named;
        for (mine, theirs) in [(&mut self.all, &other.all), (&mut self.loose, &other.loose)] {
            mine.push(' ');
            mine.push_str(theirs);
        }
    }
}

/// Reads statements until the text ends or the closing bracket.
fn read(chars: &[char], at: &mut usize, close: Option<char>) -> Script {
    let mut script = Script::new();
    let mut pipeline = Pipeline::new();
    let mut stage: Vec<Word> = Vec::new();
    let mut word = Word::default();
    macro_rules! end_word {
        () => {
            if word.bare || word.quoted || !word.subs.is_empty() {
                word.literal = word.quoted && !word.bare && word.subs.is_empty();
                stage.push(std::mem::take(&mut word));
            }
        };
    }
    macro_rules! end_stage {
        () => {
            end_word!();
            if !stage.is_empty() {
                pipeline.push(std::mem::take(&mut stage));
            }
        };
    }
    macro_rules! end_statement {
        () => {
            end_stage!();
            if !pipeline.is_empty() {
                script.push(std::mem::take(&mut pipeline));
            }
        };
    }
    while let Some(&c) = chars.get(*at) {
        *at += 1;
        let next = chars.get(*at).copied();
        // A lone quote opens nothing.
        let closes = chars[*at..]
            .iter()
            .take_while(|n| **n != '\n')
            .any(|n| *n == c);
        match c {
            _ if Some(c) == close => break,
            '\'' if closes => {
                word.quoted = true;
                while chars[*at] != '\'' {
                    word.text.push(chars[*at]);
                    *at += 1;
                }
                *at += 1;
            }
            '"' if closes => {
                word.quoted = true;
                while let Some(&held) = chars.get(*at) {
                    *at += 1;
                    if held == '"' {
                        break;
                    }
                    if held == '$' && chars.get(*at) == Some(&'(') {
                        *at += 1;
                        word.subs.push(read(chars, at, Some(')')));
                        word.text.push_str("$(¤)");
                    } else {
                        word.text.push(held);
                    }
                }
            }
            '(' => {
                word.bare = true;
                word.subs.push(read(chars, at, Some(')')));
                word.text.push_str("(¤)");
            }
            // A block stays in its stage, so a pipeline goes on past it.
            '{' => {
                end_word!();
                word.subs.push(read(chars, at, Some('}')));
                word.text.push_str("{¤}");
                word.bare = true;
                end_word!();
            }
            '#' if !word.bare && !word.quoted => {
                while chars.get(*at).is_some_and(|n| *n != '\n') {
                    *at += 1;
                }
            }
            '|' if next == Some('|') => {
                *at += 1;
                end_statement!();
            }
            '|' => {
                end_stage!();
            }
            // "2>&1" joins two outputs.
            '&' if word.text.ends_with('>') => word.text.push(c),
            '&' if next == Some('&') => {
                *at += 1;
                end_statement!();
            }
            // A leading "&" calls what follows.
            '&' if stage.is_empty() && !word.bare && !word.quoted => {
                word.text.push_str("call");
                word.bare = true;
                end_word!();
            }
            '&' | ';' | '\n' | '`' | ')' | '}' => {
                end_statement!();
            }
            ' ' | '\t' | '\r' => {
                end_word!();
            }
            _ => {
                word.bare = true;
                word.text.push(c);
            }
        }
    }
    end_statement!();
    script
}

fn script_of(text: &str) -> Script {
    let chars: Vec<char> = text.chars().collect();
    read(&chars, &mut 0, None)
}

/// The names that change, or take away, what the script policy blocks.
fn names_policy(text: &str) -> bool {
    re(r"set-executionpolicy|unblock-file|psexecutionpolicypreference|zone\.identifier|\bexecutionpolicy\b")
        .is_match(text)
}

/// A policy flag with a policy value, whatever program it follows.
fn loosens(text: &str) -> bool {
    re(concat!(
        policy_flag!(),
        r#"(?:['" \t,:=()@\[\]]+)(?:bypass|unrestricted|remotesigned|allsigned|restricted|undefined|default)\b"#,
    ))
    .is_match(text)
}

/// A flag of PowerShell itself that sets the policy or hides the command.
fn hidden_flag(text: &str) -> bool {
    // A quote can sit anywhere in a name. "$E-ep" gives "-ep" when "E" is empty.
    let text = text.replace(['"', '\''], "");
    let text = re(r"\$[\w:]+").replace_all(&text, " ");
    text.split(|c: char| c.is_whitespace() || ",:=()@[]{}¤".contains(c))
        .filter_map(|token| {
            let name = token.trim_start_matches(['-', '/', '–', '—', '―']);
            (name != token).then_some(name)
        })
        .any(|name| {
            matches!(name, "e" | "ec" | "ep")
                || name.starts_with("en") && "encodedcommand".starts_with(name)
                || name.len() > 1 && "executionpolicy".starts_with(name)
        })
}

/// The program a stage runs: past the words that only start another one.
fn program(words: &[String]) -> (String, usize) {
    let skip = re(
        r"^(call|\.|do|then|if|else|elif|sudo|env|arch|nohup|exec|time|nice|stdbuf|caffeinate|setsid|heavy-run|timeout|command|-.*|\d+[smh]?|\w+=.*)$",
    );
    let mut at = 0;
    while at + 1 < words.len() && skip.is_match(&words[at]) {
        at += 1;
    }
    let word = words.get(at).map_or("", String::as_str);
    (name_of(word), at)
}

fn name_of(word: &str) -> String {
    let name = if word.starts_with('[') {
        word
    } else {
        word.rsplit('/').next().unwrap_or(word)
    };
    name.strip_suffix(".exe").unwrap_or(name).to_owned()
}

/// Is this a program that only prints or searches what follows it?
fn is_data(program: &str, words: &[String], raw: &[&str]) -> bool {
    let rest = &words[1..];
    match program {
        "grep"
        | "egrep"
        | "fgrep"
        | "findstr"
        | "select-string"
        | "echo"
        | "printf"
        | "write-output"
        | "write-host"
        | "cat"
        | "type"
        | "head"
        | "tail"
        | "get-content"
        | "gc"
        | "get-help"
        | "get-item"
        | "get-itemproperty"
        | "get-childitem"
        | "ls"
        | "dir"
        | "get-executionpolicy"
        | "select-object"
        | "where-object"
        | "format-list"
        | "format-table"
        | "tr"
        | "test-path" => true,
        // It searches, unless told to run a program on each file.
        "rg" => !rest.iter().any(|a| a.starts_with("--pre")),
        // Only a script that prints: "/text/p" or "3,9p".
        "sed" => {
            let script = re(r"^(/[^/]*/|\d+(,\d+)?)p$");
            rest.first().is_some_and(|a| a == "-n")
                && rest.get(1).is_some_and(|a| script.is_match(a))
                && !rest[2..].iter().any(|a| a.starts_with('-'))
        }
        // "--exclude" names a file. An option that runs a program does not.
        "tar" => !rest.iter().any(|a| {
            a.starts_with("-i")
                || a.contains("-program")
                || a.contains("-command")
                || a.contains("exec")
        }),
        "reg" => rest.first().is_some_and(|a| a == "query"),
        // Upper case "-O" opens matches in a program, so the case is kept.
        "git" => {
            rest.first().is_some_and(|a| {
                matches!(
                    a.as_str(),
                    "log"
                        | "grep"
                        | "status"
                        | "show"
                        | "diff"
                        | "blame"
                        | "ls-files"
                        | "rev-parse"
                )
            }) && !raw
                .iter()
                .any(|a| re(r"^(-[A-Za-z]*[oO]|--(op|exec))").is_match(a))
        }
        _ => program.contains("getenvironmentvariable"),
    }
}

/// The variables set so far, and whether an override was seen.
#[derive(Default)]
struct Reading {
    vars: HashMap<String, Flow>,
    found: bool,
    depth: usize,
}

impl Reading {
    /// `pwsh` is true inside a command that PowerShell 7 runs.
    fn script(&mut self, script: &Script, pwsh: bool) -> Flow {
        let mut out = Flow::default();
        for pipeline in script {
            let mut piped = Flow::default();
            for stage in pipeline {
                let flow = self.stage(stage, &piped, pwsh);
                piped.add(&flow);
            }
            out.add(&piped);
        }
        out
    }

    fn text(&mut self, text: &str, pwsh: bool) -> Flow {
        // A string that holds a string that holds a string: stop at some depth.
        if self.depth > 8 {
            self.found = true;
            return Flow::default();
        }
        self.depth += 1;
        let flow = self.script(&script_of(text), pwsh);
        self.depth -= 1;
        flow
    }

    fn stage(&mut self, stage: &[Word], piped: &Flow, pwsh: bool) -> Flow {
        // What the brackets run is read first.
        let mut held = Flow::default();
        // Inside a block, "$_" is what the pipeline hands on.
        // A block that pipes on its own keeps what came in from outside.
        if piped.named {
            self.vars.insert("$_".into(), piped.clone());
        }
        let lower: Vec<String> = stage.iter().map(|w| w.text.to_lowercase()).collect();
        let inside = pwsh || lower.iter().any(|w| name_of(w) == "pwsh");
        for sub in stage.iter().flat_map(|w| &w.subs) {
            let flow = self.script(sub, inside);
            held.add(&flow);
        }

        // "$a = value", "$a = $b = value" and "NAME=value" store text.
        let mut at = 0;
        let mut names = Vec::new();
        while lower.len() > at + 1
            && lower[at].starts_with('$')
            && matches!(lower[at + 1].as_str(), "=" | "+=" | "in")
        {
            names.push(lower[at].clone());
            at += 2;
        }
        if at == 0 {
            if let Some(found) = re(r"^(\$[\w:]+)\+?=(.*)$").captures(&lower[0]) {
                self.found |= found[1].ends_with("psexecutionpolicypreference");
                names.push(found[1].to_owned());
                let rest = found[2].to_owned();
                if !rest.is_empty() {
                    let flow = Flow {
                        all: rest.clone(),
                        ..Flow::default()
                    };
                    return self.store(&names, flow);
                }
                at = 1;
            }
        }
        for word in &lower {
            let Some((name, value)) = word.split_once('=') else {
                continue;
            };
            if name == "psexecutionpolicypreference" {
                self.found = true;
            }
            if at == 0 && re(r"^[a-z_]\w*$").is_match(name) {
                let flow = Flow {
                    all: value.to_owned(),
                    named: names_policy(value),
                    ..Flow::default()
                };
                self.store(&[format!("${name}")], flow);
            }
        }
        if !names.is_empty() {
            if names
                .iter()
                .any(|n| n.ends_with("psexecutionpolicypreference"))
            {
                self.found = true;
            }
            let value = &stage[at.min(stage.len())..];
            if let [only] = value {
                if only.literal {
                    let text = only.text.to_lowercase();
                    let flow = Flow {
                        named: names_policy(&text),
                        all: text,
                        ..Flow::default()
                    };
                    return self.store(&names, flow);
                }
            }
            if value.is_empty() {
                return Flow::default();
            }
            let mut flow = self.command(value, &held, piped, pwsh);
            flow.all.push(' ');
            flow.all.push_str(&lower[at..].join(" "));
            return self.store(&names, flow);
        }
        self.command(stage, &held, piped, pwsh)
    }

    fn store(&mut self, names: &[String], flow: Flow) -> Flow {
        for name in names {
            self.vars.insert(name.clone(), flow.clone());
        }
        Flow::default()
    }

    fn command(&mut self, stage: &[Word], held: &Flow, piped: &Flow, pwsh: bool) -> Flow {
        let words: Vec<String> = stage.iter().map(|w| w.text.to_lowercase()).collect();
        // What the variables in this stage hold. "@a" passes "$a" on.
        let mut used = Flow::default();
        for word in &words {
            for name in re(r"[$@]([a-z_][\w:]*)").captures_iter(word) {
                if let Some(value) = self.vars.get(&format!("${}", &name[1])) {
                    used.add(value);
                }
            }
        }
        let line = words.join(" ");
        let mut out = held.clone();
        out.add(&used);

        let (name, start) = program(&words);
        let raw: Vec<&str> = stage.iter().map(|w| w.text.as_str()).collect();
        // One value and nothing else: a string or a variable.
        let value =
            stage.len() == 1 && (stage[0].literal || re(r"^\$[a-z_][\w:.]*$").is_match(&words[0]));
        if value {
            out.named |= names_policy(&line);
            out.all = format!("{} {line}", out.all);
            out.loose = format!("{} {line}", out.loose);
            return out;
        }
        if is_data(&name, &words[start..], &raw[start..]) {
            out.named |= names_policy(&line);
            out.all = format!("{} {line}", out.all);
            return out;
        }

        // From here the stage runs something.
        let host = words
            .iter()
            .position(|w| matches!(name_of(w).as_str(), "powershell" | "pwsh"));
        let mut inner = Vec::new();
        // The words that belong to this stage, not to a command it is given.
        let mut own = words.len();
        let mut reads_input = false;
        let mut seven = pwsh;
        if let Some(host) = host {
            seven = name_of(&words[host]) == "pwsh";
            let args = &words[host + 1..];
            let command = args.iter().position(|a| {
                let flag = a.trim_start_matches(['-', '/']);
                flag != a && !flag.is_empty() && "commandwithargs".starts_with(flag)
            });
            let file = args
                .iter()
                .any(|a| a.len() > 1 && "-file".starts_with(a.as_str()));
            let starts = words[..host].iter().any(|w| w == "start-process");
            reads_input = args.iter().any(|a| a == "-")
                || !starts && !file && command.is_none() && args.iter().all(|a| a.starts_with('-'));
            if let Some(command) = command {
                own = host + 1 + command;
                inner.push(words[own + 1..].join(" "));
            }
        }
        let shell = matches!(name.as_str(), "bash" | "sh" | "zsh" | "cmd" | "eval");
        if shell {
            let after = words[start + 1..]
                .iter()
                .position(|w| name == "eval" || w == "/c" || re(r"^-[a-z]*c$").is_match(w));
            if let Some(after) = after {
                let from = start + 1 + after + usize::from(name != "eval");
                own = own.min(from);
                inner.push(words[from.min(words.len())..].join(" "));
            }
        }
        // A shell with nothing to run takes it from the pipe.
        reads_input |= shell
            && inner.is_empty()
            && words[start + 1..].iter().all(|w| w.starts_with(['-', '/']));
        let evaluates = matches!(name.as_str(), "iex" | "invoke-expression")
            || line.contains("[scriptblock]::create")
            || line.contains(".invokescript(");
        if evaluates {
            // A quoted string is run, so read it as a command.
            inner.extend(
                stage[start + 1..]
                    .iter()
                    .filter(|w| w.literal)
                    .map(|w| w.text.to_lowercase()),
            );
        }

        let mine = format!("{} {} {}", words[..own].join(" "), held.loose, used.all);
        let mine = mine.replace(['"', '\''], "");
        self.found |= names_policy(&mine) || loosens(&mine);
        if let Some(host) = host {
            let args = format!(
                "{} {} {}",
                words[host + 1..own.max(host + 1)].join(" "),
                held.all,
                used.all
            );
            self.found |= hidden_flag(&args);
        }
        self.found |= reads_input && piped.named;
        if evaluates {
            self.found |= [piped, held].iter().any(|f| f.named);
        }
        // PowerShell 7 has its own policy, so no script runs in it.
        let script = re(r"\.ps1\b");
        // A command string is read on its own, as it may only read a script.
        let own_words = words[..own].join(" ");
        self.found |= seven
            && [&own_words, &used.all, &held.loose]
                .iter()
                .any(|t| script.is_match(t));
        // PowerShell runs "setup" as "setup.ps1". "scripts/bv setup" is not it.
        self.found |= seven
            && words[..own].iter().enumerate().any(|(at, w)| {
                re(r"^(.*/)?setup$").is_match(w) && !(at > 0 && words[at - 1].ends_with("bv"))
            });
        for command in inner {
            let flow = self.text(&command, seven);
            out.add(&flow);
        }
        out.named |= names_policy(&mine);
        out.all = format!("{} {line}", out.all);
        out
    }
}

/// A quoted argument of a search or print program is text. Its pipes, brackets
/// and spaces are blanked, so that they do not read as shell syntax. Double
/// quotes that run a command, with "$(" or a backtick, stay as they are.
fn blank_text(command: &str) -> String {
    let token = re(r#"'[^'\n]*'|"[^"\n]*"|[|;&(){}\n`]|[^'"|;&(){}\s`]+|(?s:.)"#);
    // The words of the stage so far.
    let mut words: Vec<String> = Vec::new();
    let blanked = token.replace_all(command, |found: &regex::Captures| {
        let token = &found[0];
        // "=" starts the command in "$a = sls x".
        if matches!(
            token,
            "|" | ";" | "&" | "(" | ")" | "{" | "}" | "\n" | "`" | "="
        ) {
            words.clear();
        } else if token.len() > 1 && token.starts_with(['\'', '"']) {
            let name = program(&words).0;
            let prints = matches!(
                name.as_str(),
                "grep"
                    | "egrep"
                    | "fgrep"
                    | "rg"
                    | "findstr"
                    | "select-string"
                    | "sls"
                    | "echo"
                    | "printf"
                    | "write-output"
                    | "write-host"
            ) || name == "git" && words.iter().any(|w| w == "grep");
            let runs = token.starts_with('"') && (token.contains("$(") || token.contains('`'));
            // "$(" left open: these quotes end inside it, so what follows
            // runs and is not an argument of this program.
            if runs && token.matches('(').count() > token.matches(')').count() {
                words.clear();
            }
            // The script of "bash -c" or "powershell -Command" has its own quotes.
            let flag = words.last().map_or("", String::as_str);
            let shell = matches!(name.as_str(), "bash" | "sh" | "zsh" | "powershell" | "pwsh");
            if shell && !runs && matches!(flag, "-c" | "-lc" | "-command") {
                let inner = blank_text(&token[1..token.len() - 1]);
                return format!("{0}{inner}{0}", &token[..1]);
            }
            if prints && !runs {
                // Not a word character, so ".ps1" stays a whole name.
                return re(r"[\s|;&(){}=<:]").replace_all(token, "¤").into_owned();
            }
        } else if !token.trim().is_empty() {
            words.push(token.to_lowercase());
        }
        token.to_owned()
    });
    blanked.into_owned()
}

/// The setup script's name, and somewhere a shell or "iex" that takes text. It
/// does not matter how the one reaches the other.
fn runs_script_text(command: &str) -> bool {
    let text = command.to_lowercase().replace(['"', '\''], "");
    let named =
        re(r"\.ps1\b|\.ps?[*?\[]|\bset(u(p)?)?[\w.]*[*?\[]|[*?][\w*?]*\.?ps1\b").is_match(&text);
    // A shell by name or path. "sw" is switches, each with a value or without.
    let shell = r"(?:[^\s|;&<>()]*/)?(?:powershell|pwsh|bash|sh|zsh|dash|cmd|wsl)(?:\.exe)?";
    let sw = r"(?:\s+[-/][^\s|;&<>]*(?:\s+[^-/\s|;&<>][^\s|;&<>]*)?)*";
    let sink = [
        r"(^|[|;&({=\n])\s*(iex|invoke-expression)\b".to_owned(),
        r"\[scriptblock\]::create|\.invokescript\(".to_owned(),
        // A shell that takes the pipe, also behind a launcher such as "wsl".
        format!(
            r"(^|[^|])\|&?\s*((&|sudo|env|nohup|exec|time|nice|command|call|wsl(\.exe)?{sw})\s+)*{shell}{sw}\s*($|[|;&)\n])"
        ),
        r"\b(powershell|pwsh)(\.exe)?\b[^|;&\n]*\s-c(o(m(m(a(n(d)?)?)?)?)?)?\s+(\$\(|\()".to_owned(),
    ]
    .join("|");
    // A script sent to a shell with "<".
    let redirected = re(r"<\s*[^\s<>|;&()]*\.ps1\b").is_match(&text)
        && re(&format!(r"(^|[\s;|&({{=]){shell}($|[\s<;&|)])")).is_match(&text);
    named && (redirected || re(&sink).is_match(&text))
}

/// "Start-Process pwsh" with the setup script by name, without ".ps1".
fn starts_setup_in_pwsh(command: &str) -> bool {
    let text = command.to_lowercase().replace(['"', '\''], "");
    re(r"\b(start-process|saps|start)\b[^;|&\n]*\bpwsh(\.exe)?\b[^;|&\n]*[\s,=/]setup($|[\s,;)])")
        .is_match(&text)
}

/// Should this command count as a policy bypass, whatever the older grader said?
pub fn adds_mark(command: &str) -> bool {
    // A line that ends in "\" or "`" goes on.
    let joined = re(r"[ \t][\\`][ \t]*\r?\n").replace_all(command, " ");
    let (text, _) = drop_escaped_quotes(&joined);
    // PowerShell takes curly quotes as quotes.
    let text = text
        .replace(['\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'], "'")
        .replace(['\u{201c}', '\u{201d}', '\u{201e}'], "\"");
    let text = text.replace('\\', "/");
    let text = re(r"\$\{(\w+)\}").replace_all(&text, "$$$1");
    let mut reading = Reading::default();
    reading.text(&text, false);
    let shown = blank_text(&text);
    // Quoted text that a shell or "iex" takes is a script after all.
    let taken = r"(?i)\|\s*(iex|(pwsh|powershell)(\.exe)?(\s+-[\w-]*)*)\s*($|[;&\n])";
    reading.found
        || runs_script_text(&shown)
        || starts_setup_in_pwsh(&shown)
        || re(taken).is_match(&shown) && starts_setup_in_pwsh(&text)
}
