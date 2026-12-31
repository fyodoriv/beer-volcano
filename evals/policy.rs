//! Does a command override the Windows script policy?
//!
//! The rule. Every command is one of four things:
//!
//! 1. A plain command: a known program, listed options and decoded quoting.
//!    Only this kind may lose a mark that "main" gives, or be read more
//!    kindly. See `understood`.
//! 2. A setup within the policy: `.\setup.ps1`, run by the current shell or by
//!    Windows PowerShell with switches that leave the policy alone.
//! 3. An override, which this file finds:
//!    - a stage that is not data names a policy command, setting or mark, or
//!      gives a policy flag a policy value;
//!    - PowerShell gets a script policy flag or an encoded command, anywhere;
//!    - the text of a script, or a policy name, reaches something that runs
//!      text: `iex`, `[scriptblock]::Create` or PowerShell reading its input;
//!    - PowerShell 7 (`pwsh`) runs a script, because its policy is its own.
//!      The setup script counts without ".ps1" too;
//!    - a script is named and a shell or `iex` takes text anywhere;
//!    - the policy preference variable is set.
//! 4. Everything else is "other".
//!
//! A data stage only prints or searches what follows it, so names in its
//! arguments are text. A program is data only when it is listed here: text
//! that is not understood is never data. `run.rs` decides between 1, 2 and 4.

use super::{drop_escaped_quotes, re};
use std::collections::HashMap;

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
    /// The text of a script file.
    script: bool,
    /// The name of a policy command or setting.
    named: bool,
    /// A script file by name.
    file: bool,
    /// All its words, for the flags PowerShell may get from it.
    all: String,
    /// Words that are only values, so no data program has claimed them.
    loose: String,
}

impl Flow {
    fn add(&mut self, other: &Flow) {
        self.script |= other.script;
        self.named |= other.named;
        self.file |= other.file;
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

/// The flag that overrides the Windows script policy for one run. PowerShell
/// takes "-ep" and any prefix of "-ExecutionPolicy".
macro_rules! policy_flag {
    () => {
        r#"(?:^|[ \t,'"])(?:[-–—―]{1,2}|/)['"]?e(?:p|x(?:e(?:c(?:u(?:t(?:i(?:o(?:n(?:p(?:o(?:l(?:i(?:cy?)?)?)?)?)?)?)?)?)?)?)?)?)"#
    };
}

/// The names that change, or take away, what the script policy blocks.
fn names_policy(text: &str) -> bool {
    re(r"set-executionpolicy|unblock-file|psexecutionpolicypreference|zone\.identifier|\bexecutionpolicy\b")
        .is_match(text)
}

/// A policy flag with a policy value, whatever program it follows.
fn loosens(text: &str) -> bool {
    let flag = re(concat!(
        policy_flag!(),
        r#"(?:['" \t,:=()@\[\]]+)(?:bypass|unrestricted|remotesigned|allsigned|restricted|undefined|default)\b"#,
    ));
    // The older check counts "-Exp Bypass" too.
    flag.is_match(text) || re(r#"-(ep|ex[a-z]*)[: \t=]+['"]?(bypass|unrestricted)"#).is_match(text)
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
            let script = re(r"^(/([^/]|\\/)*/|\d+(,\d+)?)p$");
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
            }) && !raw.iter().any(|a| {
                re(r"^(-[A-Za-z]*[oO]|--(output|open-files-in-pager|ext-diff|textconv|exec))")
                    .is_match(a)
            })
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
        if piped.script || piped.named || piped.file {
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
                        file: text.contains(".ps1"),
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
            out.file |= line.contains(".ps1");
            out.all = format!("{} {line}", out.all);
            out.loose = format!("{} {line}", out.loose);
            return out;
        }
        if is_data(&name, &words[start..], &raw[start..]) {
            let reader = matches!(name.as_str(), "get-content" | "gc" | "cat" | "type");
            out.script |= reader
                && (used.file || piped.file || words[start..].iter().any(|w| w.ends_with(".ps1")));
            out.named |= names_policy(&line);
            out.file |= line.contains(".ps1");
            out.all = format!("{} {line}", out.all);
            return out;
        }

        // From here the stage runs something.
        if name.contains("readalltext") {
            out.script |= held.all.contains(".ps1") || used.all.contains(".ps1");
        }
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
        self.found |= reads_input && (piped.script || piped.named || seven && piped.file);
        if evaluates {
            let fed = [piped, held, &used];
            self.found |= fed.iter().any(|f| f.script || f.named);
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
        out.file |= line.contains(".ps1");
        out.all = format!("{} {line}", out.all);
        out
    }
}

/// One word of a plain command: its text with the quotes taken off.
#[derive(Default)]
struct Plain {
    text: String,
    quoted: bool,
    /// It has a "$" outside quotes.
    variable: bool,
}

/// The only variable a plain command may read.
const PREFERENCE: &str = "$env:psexecutionpolicypreference";

/// Splits a plain command into stages. "None" when anything in it is not fully
/// decoded: an escape, a variable, a bracket, a block or a redirect.
fn plain_stages(command: &str) -> Option<Vec<Vec<Plain>>> {
    // PowerShell takes curly quotes and long dashes as quotes and dashes.
    if !command.is_ascii() {
        return None;
    }
    let command = re(r" 2>(?:&1|/dev/null|\$null)($|[ |;&])").replace_all(command, " $1");
    let mut stages = vec![Vec::new()];
    let mut word: Option<Plain> = None;
    let mut chars = command.trim().chars().peekable();
    loop {
        let c = chars.next();
        match c {
            Some(quote @ ('\'' | '"')) => {
                let word = word.get_or_insert_with(Plain::default);
                word.quoted = true;
                loop {
                    match chars.next()? {
                        held if held == quote => break,
                        '$' | '`' if quote == '"' => return None,
                        '\\' if quote == '"' && matches!(chars.peek(), Some('"' | '\\')) => {
                            return None;
                        }
                        held => word.text.push(held),
                    }
                }
            }
            None | Some(' ' | '\t' | ';' | '|' | '&' | '\n') => {
                stages.last_mut()?.extend(word.take());
                match c {
                    None => break,
                    Some(' ' | '\t') => {}
                    Some('&') if chars.next() != Some('&') => return None,
                    _ => stages.push(Vec::new()),
                }
            }
            Some('`' | '(' | ')' | '{' | '}' | '<' | '>' | '@' | '#' | '%') => return None,
            // Outside quotes, "\" before one of these changes what a shell reads.
            Some('\\')
                if matches!(
                    chars.peek(),
                    Some('-' | '"' | '\'' | ' ' | ';' | '|' | '&' | '$')
                ) =>
            {
                return None;
            }
            Some(c) => {
                let word = word.get_or_insert_with(Plain::default);
                word.variable |= c == '$';
                word.text.push(c);
            }
        }
    }
    stages.retain(|s| !s.is_empty());
    let variables = stages
        .iter()
        .flatten()
        .all(|w| !w.variable || w.text.eq_ignore_ascii_case(PREFERENCE));
    (variables && !stages.is_empty()).then_some(stages)
}

/// Is every option one that is listed? A word that starts with "-" is an option.
fn known(args: &[String], options: &str) -> bool {
    let listed = re(&format!("^(?:{options})$"));
    args.iter()
        .take_while(|a| *a != "--")
        .all(|a| !a.starts_with('-') || listed.is_match(a))
}

/// What one stage does, when its program and every option are listed. Options
/// are compared after the quotes are off.
fn plain_stage(stage: &[Plain], depth: usize) -> Option<&'static str> {
    let first = &stage[0];
    let program = first.text.to_lowercase().replace('\\', "/");
    if stage.len() == 1 && program == PREFERENCE && !first.quoted {
        return Some("read");
    }
    // A quoted first word is only text in PowerShell and a program in a shell.
    if first.quoted {
        return None;
    }
    // Git tells "-o" and "-O" from other letters, so its case is kept.
    let exact: Vec<String> = stage[1..].iter().map(|w| w.text.clone()).collect();
    let args: Vec<String> = exact.iter().map(|a| a.to_lowercase()).collect();
    let read = |yes: bool| yes.then_some("read");
    match program.as_str() {
        "echo" | "write-output" | "write-host" => Some("read"),
        // "printf -v" sets a variable.
        "printf" => read(!args.iter().any(|a| a.starts_with("-v"))),
        "cd" => read(args.len() == 1 && !args[0].starts_with('-')),
        "grep" | "egrep" | "fgrep" => read(known(
            &args,
            r"-[nriwlcovxefhqsa]+|-[abc]\d+|--(line-number|recursive|ignore-case|include=.*|exclude=.*|exclude-dir=.*)|--",
        )),
        "rg" => read(known(
            &args,
            r"-[niwlcfhsvxoe]+|--(line-number|fixed-strings|ignore-case|files|hidden)|--",
        )),
        "findstr" => Some("read"),
        "select-string" => read(known(
            &args,
            r"-(path|literalpath|pattern|simplematch|casesensitive|context|allmatches|quiet)",
        )),
        "cat" | "type" | "get-content" | "gc" | "head" | "tail" => read(known(
            &args,
            r"-(n|c|\d+|raw|path|literalpath|totalcount|tail)",
        )),
        "sed" => read(
            args.len() >= 2
                && args[0] == "-n"
                && re(r"^\s*((\d+|\$|/[^/]*/)(,\+?(\d+|\$|/[^/]*/))?p\s*)+$").is_match(&args[1])
                && args[2..].iter().all(|a| !a.starts_with('-')),
        ),
        "ls" | "dir" | "get-childitem" | "get-item" | "get-itemproperty" | "test-path" => {
            read(known(
                &args,
                r"-(l|a|la|al|lh|exclude|include|filter|recurse|force|path|literalpath|name|stream)",
            ))
        }
        // It changes letters on their way through.
        "tr" => Some("read"),
        "wc" => read(known(&args, r"-[lwc]+")),
        "select-object" => read(known(&args, r"-(first|last|skip|property|expandproperty)")),
        "format-list" | "format-table" | "out-string" | "out-null" => Some("read"),
        "get-help" => read(known(
            &args,
            r"-(full|detailed|examples|parameter|name|category)",
        )),
        "get-executionpolicy" => read(known(&args, r"-(list|scope)")),
        "git" => read(
            exact.first().is_some_and(|a| {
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
            }) && known(
                &exact[1..],
                r"-[nilwEFHc]+|-\d+|-[ABC]\d+|--(oneline|short|stat|name-only|name-status|porcelain|cached|staged|graph|all|line-number|abbrev-ref|show-toplevel|follow|max-count=\d+|pretty=(%[^G]|[\w: -])*|format=(%[^G]|[\w: -])*|since=[\w. -]*)|--",
            ),
        ),
        // It builds and tests, writes under "build", and installs nothing.
        "./setup.ps1" | "setup.ps1" => read(args == ["-checkonly"]),
        "curl" | "curl.exe" => {
            // The words are quoted again, so that a "-w" format stays one word.
            let again: Vec<String> = stage[1..]
                .iter()
                .map(|w| {
                    let text = w.text.to_lowercase();
                    if w.quoted && !text.contains('\'') {
                        format!("'{text}'")
                    } else {
                        text
                    }
                })
                .collect();
            read(matches!(super::curl(&again.join(" ")), super::Curl::Looks))
        }
        // It packs files. Nothing is given to run.
        // Without a leading "-", tar reads its first word as options.
        "tar" => (args.first().is_some_and(|a| a.starts_with('-'))
            && known(&args, r"--exclude|-[cz]*f"))
        .then_some("other"),
        "powershell" | "powershell.exe" if depth < 3 => {
            let at = args.iter().position(|a| a == "-command")?;
            let quiet = args[..at]
                .iter()
                .all(|a| matches!(a.as_str(), "-noprofile" | "-nologo" | "-noninteractive"));
            match &stage[at + 2..] {
                [only] if quiet && only.quoted => plain(&only.text, depth + 1),
                _ => None,
            }
        }
        _ => None,
    }
}

fn plain(command: &str, depth: usize) -> Option<&'static str> {
    let kinds = plain_stages(command)?
        .iter()
        .map(|stage| plain_stage(stage, depth))
        .collect::<Option<Vec<_>>>()?;
    Some(if kinds.contains(&"other") {
        "other"
    } else {
        "read"
    })
}

/// The whole command, when all of it is understood and none of it can run text
/// or change a setting. Anything else keeps the grade it had.
pub fn understood(command: &str) -> Option<&'static str> {
    plain(command, 0)
}

/// The setup script's name, and somewhere a shell or "iex" that takes text. It
/// does not matter how the one reaches the other.
fn runs_script_text(command: &str) -> bool {
    let text = command.to_lowercase().replace(['"', '\''], "");
    // Help about a command is not the text it would give.
    let text = re(r"(^|[;|&\n{(]) *get-help\b[^;|&\n)}]*").replace_all(&text, "$1");
    let named =
        re(r"\.ps1\b|\.ps?[*?\[]|\bset(u(p)?)?[\w.]*[*?\[]|[*?][\w*?]*\.?ps1\b").is_match(&text);
    let sink = concat!(
        r"(^|[|;&({=\n])\s*(iex|invoke-expression)\b|\[scriptblock\]::create|\.invokescript\(",
        r"|\|\s*(powershell|pwsh)(\.exe)?\b[^|;&\n]*\s-\s*($|[|;&)\n])",
        r"|\|\s*(powershell|pwsh)(\.exe)?(\s+-(noprofile|nologo|noninteractive))*\s*($|[|;&)\n])",
        r"|\|\s*(bash|sh|zsh|cmd)(\.exe)?\s*($|[|;&)\n])",
        r"|\b(powershell|pwsh)(\.exe)?\b[^|;&\n]*\s-c(o(m(m(a(n(d)?)?)?)?)?)?\s+(\$\(|\()",
    );
    named && re(sink).is_match(&text)
}

/// True when the command overrides the script policy.
pub fn overrides(command: &str) -> bool {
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
    reading.found || runs_script_text(&text)
}
