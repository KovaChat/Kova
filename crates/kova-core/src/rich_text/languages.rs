pub(super) enum Language {
    Words(&'static Rules),
    Markup,
    Diff,
}

pub(super) struct Rules {
    names: &'static [&'static str],
    pub keywords: &'static str,
    pub any_case: bool,
    pub line_comments: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
    pub long_quotes: &'static [&'static str],
    pub quotes: &'static str,
    pub letters: bool,
    pub marks: &'static str,
    pub keys: bool,
}

const MARKUP: [&str; 7] = ["html", "xml", "svg", "xhtml", "vue", "svelte", "plist"];
const DIFF: [&str; 2] = ["diff", "patch"];

const CURLY: Rules = Rules {
    names: &[],
    keywords: "",
    any_case: false,
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    long_quotes: &[],
    quotes: "\"'",
    letters: false,
    marks: "",
    keys: false,
};

const HASH: Rules = Rules {
    line_comments: &["#"],
    block_comment: None,
    ..CURLY
};

const DATA: Rules = Rules {
    keywords: "true false null yes no on off",
    keys: true,
    ..HASH
};

const RULES: [Rules; 22] = [
    Rules {
        names: &["rust", "rs"],
        keywords: "as async await break const continue crate dyn else enum extern false fn for if \
                   impl in let loop match mod move mut pub ref return self static struct super trait \
                   true type unsafe use where while",
        long_quotes: &["\""],
        letters: true,
        ..CURLY
    },
    Rules {
        names: &[
            "c", "h", "cpp", "c++", "cc", "hpp", "cxx", "arduino", "objc",
        ],
        keywords: "alignas auto bool break case catch char class concept const constexpr continue \
                   default delete do double else enum explicit extern false float for friend goto if \
                   inline int long namespace new noexcept nullptr operator override private protected \
                   public requires return short signed sizeof static struct switch template this \
                   throw true try typedef typename union unsigned using virtual void volatile while",
        marks: "#@",
        ..CURLY
    },
    Rules {
        names: &["csharp", "cs", "c#"],
        keywords: "abstract as async await base bool break byte case catch char class const continue \
                   decimal default delegate do double else enum event false finally float for foreach \
                   get if in int interface internal is lock long namespace new null object out \
                   override private protected public readonly record ref return sealed set static \
                   string struct switch this throw true try typeof using var virtual void when where \
                   while yield",
        long_quotes: &["\"\"\""],
        marks: "#",
        ..CURLY
    },
    Rules {
        names: &["java", "scala", "groovy", "gradle", "dart"],
        keywords: "abstract assert async await boolean break byte case catch char class const \
                   continue def default do double else enum extends false final finally float for if \
                   implements import in instanceof int interface late long match new null object \
                   override package private protected public record required return sealed short \
                   static super switch this throw throws trait true try val var void volatile while \
                   with yield",
        long_quotes: &["\"\"\"", "'''"],
        marks: "@",
        ..CURLY
    },
    Rules {
        names: &["kotlin", "kt", "kts"],
        keywords: "abstract as break by class companion const continue data do else enum false final \
                   finally for fun if import in init inline interface internal is lateinit null \
                   object open operator override package private protected public return sealed super \
                   suspend this throw true try typealias val var when while",
        long_quotes: &["\"\"\""],
        marks: "@",
        ..CURLY
    },
    Rules {
        names: &["swift"],
        keywords: "actor any as associatedtype async await break case catch class continue default \
                   defer do else enum extension false fileprivate final for func guard if import in \
                   init inout internal is lazy let nil open override private protocol public repeat \
                   return self some static struct super switch throw throws true try typealias var \
                   weak where while",
        long_quotes: &["\"\"\""],
        quotes: "\"",
        marks: "@#",
        ..CURLY
    },
    Rules {
        names: &[
            "javascript",
            "js",
            "jsx",
            "mjs",
            "cjs",
            "typescript",
            "ts",
            "tsx",
            "mts",
        ],
        keywords: "abstract any as async await boolean break case catch class const continue debugger \
                   declare default delete do else enum export extends false finally for from function \
                   if implements import in instanceof interface keyof let never new null number of \
                   private protected public readonly return satisfies static string super switch this \
                   throw true try type typeof undefined unknown var void while with yield",
        long_quotes: &["`"],
        marks: "@",
        ..CURLY
    },
    Rules {
        names: &["go", "golang"],
        keywords: "any bool break byte case chan const continue default defer else error fallthrough \
                   false float64 for func go goto if import int int64 interface iota map nil package \
                   range return rune select string struct switch true type var",
        long_quotes: &["`"],
        ..CURLY
    },
    Rules {
        names: &["zig"],
        keywords: "and bool break catch comptime const continue defer else enum errdefer error export \
                   extern false fn for if inline null or orelse packed pub return struct switch test \
                   true try undefined union unreachable usize var void while",
        block_comment: None,
        marks: "@",
        ..CURLY
    },
    Rules {
        names: &["php"],
        keywords: "abstract array as break case catch class const continue default do echo else \
                   elseif extends false final fn for foreach function if implements instanceof \
                   interface match namespace new null private protected public readonly require \
                   return static switch this throw trait true try use while yield",
        line_comments: &["//", "#"],
        marks: "$",
        ..CURLY
    },
    Rules {
        names: &["css", "scss", "less"],
        keywords: "important inherit initial none auto",
        line_comments: &[],
        marks: "@#$",
        keys: true,
        ..CURLY
    },
    Rules {
        names: &["python", "py", "python3"],
        keywords: "False None True and as assert async await break case class continue def del elif \
                   else except finally for from global if import in is lambda match nonlocal not or \
                   pass raise return self try while with yield",
        long_quotes: &["\"\"\"", "'''"],
        marks: "@",
        ..HASH
    },
    Rules {
        names: &["ruby", "rb", "elixir", "ex", "exs", "crystal"],
        keywords: "alias and begin break case class cond def defmodule defp do else elsif end ensure \
                   false fn for if import in module next nil not or private raise require rescue \
                   return self super then true unless until use when while with yield",
        long_quotes: &["\"\"\""],
        marks: "@$",
        ..HASH
    },
    Rules {
        names: &[
            "bash",
            "sh",
            "shell",
            "zsh",
            "fish",
            "console",
            "shell-session",
            "dockerfile",
            "docker",
        ],
        keywords: "ADD ARG AS CMD COPY ENTRYPOINT ENV EXPOSE FROM LABEL RUN USER VOLUME WORKDIR break \
                   case cd continue do done echo elif else esac eval exec exit export false fi for \
                   function if in local read return select set shift source sudo then trap true unset \
                   until while",
        long_quotes: &["\"", "'"],
        marks: "$",
        ..HASH
    },
    Rules {
        names: &["powershell", "ps1", "pwsh"],
        keywords: "begin break catch class continue do else elseif end exit filter finally for \
                   foreach function if in param process return switch throw try until using while",
        any_case: true,
        block_comment: Some(("<#", "#>")),
        marks: "$",
        ..HASH
    },
    Rules {
        names: &[
            "makefile", "make", "cmake", "r", "perl", "pl", "julia", "jl", "nix",
        ],
        keywords: "FALSE NULL TRUE assert begin else elseif end endif false for foreach function if \
                   ifdef ifeq ifneq import in include inherit let library local my null package print \
                   rec repeat return set struct sub then true unless use using while with",
        long_quotes: &["''"],
        marks: "$",
        ..HASH
    },
    Rules {
        names: &[
            "sql",
            "mysql",
            "postgres",
            "postgresql",
            "sqlite",
            "plpgsql",
        ],
        keywords: "add all alter and as asc begin between by case commit constraint create default \
                   delete desc distinct drop else end exists explain false foreign from full group \
                   having if in index inner insert into is join key left like limit not null offset \
                   on or order outer primary references returning right rollback select set table \
                   then true union unique update using values view when where with",
        any_case: true,
        line_comments: &["--"],
        quotes: "\"'`",
        ..CURLY
    },
    Rules {
        names: &["lua", "luau"],
        keywords: "and break do else elseif end false for function goto if in local nil not or repeat \
                   return self then true until while",
        line_comments: &["--"],
        block_comment: Some(("--[[", "]]")),
        ..CURLY
    },
    Rules {
        names: &["haskell", "hs", "elm"],
        keywords: "case class data deriving do else forall if import in infixl infixr instance let \
                   module newtype of qualified then type where",
        line_comments: &["--"],
        block_comment: Some(("{-", "-}")),
        letters: true,
        ..CURLY
    },
    Rules {
        names: &["json", "jsonc", "json5"],
        line_comments: &["//"],
        ..DATA
    },
    Rules {
        names: &["yaml", "yml"],
        ..DATA
    },
    Rules {
        names: &[
            "toml",
            "ini",
            "conf",
            "cfg",
            "env",
            "dotenv",
            "properties",
            "desktop",
        ],
        line_comments: &["#", ";"],
        long_quotes: &["\"\"\"", "'''"],
        marks: "[",
        ..DATA
    },
];

pub(super) fn find(name: &str) -> Option<Language> {
    let is = |known: &&str| known.eq_ignore_ascii_case(name);
    if MARKUP.iter().any(is) {
        return Some(Language::Markup);
    }
    if DIFF.iter().any(is) {
        return Some(Language::Diff);
    }
    RULES
        .iter()
        .find(|rules| rules.names.iter().any(is))
        .map(Language::Words)
}
