//! The command surface a plugin script may call: the real nushell families, and
//! the host's own Decls last.

// region:    --- Modules

use nu_protocol::engine::StateWorkingSet;

use crate::plugin::host::{HostServices, LogSink};

// endregion: --- Modules

// region:    --- Surface

/// Register the plugin surface: what a plugin script may call, and nothing else.
///
/// The dangerous families are absent by omission, never by removal: `exit`,
/// the job family, `start`, `watch`, the clipboard, input and index families.
/// Adding a command here is how a plugin gains it.
///
/// `run-external` is registered, because `^binary` compiles only when that Decl
/// is in the state: it is what makes an external call in a plugin body load at
/// all. The child inherits the session's env: a copy of the host process
/// environment, with the session's own `$env.PWD` in place of the host's.
///
/// The host's own Decls are registered last, after every family, so a host name
/// is the session's name: a later `add_decl` for the same name wins, and the
/// session must have the host's managed `exec`, never nushell's process-replacing
/// one.
pub(super) fn register_surface<S: LogSink + Clone>(
    working_set: &mut StateWorkingSet,
    host: &HostServices,
    sink: S,
) {
    use nu_command as nu;

    macro_rules! bind {
        ($($command:expr),* $(,)?) => {
            $( working_set.add_decl(Box::new($command)); )*
        };
    }

    // -- Filters
    bind! {
        nu::All,
        nu::Any,
        nu::Append,
        nu::Chunks,
        nu::Columns,
        nu::Combinations,
        nu::Compact,
        nu::Default,
        nu::Difference,
        nu::Drop,
        nu::DropColumn,
        nu::DropNth,
        nu::Each,
        nu::Enumerate,
        nu::Every,
        nu::Find,
        nu::First,
        nu::Flatten,
        nu::Get,
        nu::GroupBy,
        nu::Headers,
        nu::Insert,
        nu::IsEmpty,
        nu::IsNotEmpty,
        nu::Interleave,
        nu::Intersect,
        nu::Items,
        nu::Join,
        nu::Take,
        nu::Merge,
        nu::MergeDeep,
        nu::Move,
        nu::TakeWhile,
        nu::TakeUntil,
        nu::Last,
        nu::Length,
        nu::Lines,
        nu::ParEach,
        nu::Peek,
        nu::Permutations,
        nu::ChunkBy,
        nu::Prepend,
        nu::Reduce,
        nu::Reject,
        nu::Rename,
        nu::Reverse,
        nu::Select,
        nu::Skip,
        nu::SkipUntil,
        nu::SkipWhile,
        nu::Slice,
        nu::Sort,
        nu::SortBy,
        nu::SplitList,
        nu::Tee,
        nu::Transpose,
        nu::Uniq,
        nu::UniqBy,
        nu::Union,
        nu::Upsert,
        nu::Update,
        nu::Values,
        nu::Where,
        nu::Window,
        nu::Wrap,
        nu::Zip,
    };

    // -- Strings
    bind! {
        nu::Ansi,
        nu::AnsiLink,
        nu::AnsiStrip,
        nu::Char,
        nu::Decode,
        nu::Encode,
        nu::DecodeHex,
        nu::EncodeHex,
        nu::DecodeBase32,
        nu::EncodeBase32,
        nu::DecodeBase32Hex,
        nu::EncodeBase32Hex,
        nu::DecodeBase64,
        nu::EncodeBase64,
        nu::Detect,
        nu::DetectColumns,
        nu::DetectType,
        nu::Parse,
        nu::Split,
        nu::SplitChars,
        nu::SplitColumn,
        nu::SplitRow,
        nu::SplitWords,
        nu::Str,
        nu::StrCapitalize,
        nu::StrContains,
        nu::StrDistance,
        nu::StrDowncase,
        nu::StrLowercase,
        nu::StrEndswith,
        nu::StrEscapeRegex,
        nu::StrExpand,
        nu::StrJoin,
        nu::StrReplace,
        nu::StrIndexOf,
        nu::StrLength,
        nu::StrReverse,
        nu::StrStats,
        nu::StrStartsWith,
        nu::StrSubstring,
        nu::StrTrim,
        nu::StrUpcase,
        nu::StrUppercase,
        nu::Format,
        nu::FormatDate,
        nu::FormatDuration,
        nu::FormatFilesize,
    };

    // -- Math
    bind! {
        nu::Math,
        nu::MathAbs,
        nu::MathAvg,
        nu::MathCbrt,
        nu::MathCeil,
        nu::MathFloor,
        nu::MathLog,
        nu::MathMax,
        nu::MathMedian,
        nu::MathMin,
        nu::MathMode,
        nu::MathProduct,
        nu::MathRound,
        nu::MathSqrt,
        nu::MathStddev,
        nu::MathSum,
        nu::MathVariance,
    };

    // -- Formats
    bind! {
        nu::From,
        nu::FromCsv,
        nu::FromJson,
        nu::FromKdl,
        nu::FromMd,
        nu::FromMsgpack,
        nu::FromMsgpackz,
        nu::FromNuon,
        nu::FromOds,
        nu::FromSsv,
        nu::FromToml,
        nu::FromTsv,
        nu::FromXlsx,
        nu::FromXml,
        nu::FROM_YAML,
        nu::FROM_YML,
        nu::To,
        nu::ToCsv,
        nu::ToJson,
        nu::ToKdl,
        nu::ToMd,
        nu::ToMsgpack,
        nu::ToMsgpackz,
        nu::ToNuon,
        nu::TO_TEXT,
        nu::TO_TXT,
        nu::ToToml,
        nu::ToTsv,
        nu::ToXml,
        nu::TO_YAML,
        nu::TO_YML,
    };

    // -- Conversions
    bind! {
        nu::Fill,
        nu::Into,
        nu::IntoBool,
        nu::IntoBinary,
        nu::IntoCellPath,
        nu::IntoDatetime,
        nu::IntoDuration,
        nu::IntoFloat,
        nu::IntoFilesize,
        nu::IntoGlob,
        nu::IntoInt,
        nu::IntoMatrix,
        nu::IntoRecord,
        nu::IntoSemver,
        nu::IntoSemverRange,
        nu::IntoString,
        nu::IntoValue,
        nu::SplitCellPath,
    };

    // -- Bytes
    bind! {
        nu::Bytes,
        nu::BytesAdd,
        nu::BytesAt,
        nu::BytesBuild,
        nu::BytesCollect,
        nu::BytesEndsWith,
        nu::BytesIndexOf,
        nu::BytesLen,
        nu::BytesRemove,
        nu::BytesReplace,
        nu::BytesReverse,
        nu::BytesSplit,
        nu::BytesStartsWith,
    };

    // -- Path
    bind! {
        nu::Path,
        nu::PathBasename,
        nu::PathDirname,
        nu::PathExists,
        nu::PathExpand,
        nu::PathJoin,
        nu::PathParse,
        nu::PathRelativeTo,
        nu::PathSelf,
        nu::PathSplit,
        nu::PathType,
    };

    // -- Date and hash
    bind! {
        nu::Date,
        nu::DateFromHuman,
        nu::DateHumanize,
        nu::DateListTimezones,
        nu::DateNow,
        nu::DateToTimezone,
        nu::Hash,
        nu::HashMd5::default(),
        nu::HashSha256::default(),
        nu::HashSha512::default(),
    };

    // -- Generators and env
    bind! {
        nu::Cal,
        nu::Seq,
        nu::SeqChar,
        nu::SeqDate,
        nu::Generate,
        nu::ExportEnv,
        nu::LoadEnv,
        nu::SourceEnv,
        nu::WithEnv,
    };

    // -- Filesystem
    bind! {
        nu::Cd,
        nu::Glob,
        nu::Ls,
        nu::Mktemp,
        nu::Open,
        nu::Rm,
        nu::Save,
        nu::Sleep,
        nu::UCp,
        nu::UMkdir,
        nu::UMv,
        nu::UTouch,
    };

    // -- Network
    bind! {
        nu::Http,
        nu::HttpDelete,
        nu::HttpGet,
        nu::HttpHead,
        nu::HttpOptions,
        nu::HttpPatch,
        nu::HttpPool,
        nu::HttpPost,
        nu::HttpPut,
        nu::Port,
        nu::VersionCheck,
        nu::Url,
        nu::UrlBuildQuery,
        nu::UrlDecode,
        nu::UrlEncode,
        nu::UrlJoin,
        nu::UrlParse,
        nu::UrlSplitQuery,
    };

    // -- Process
    bind! {
        nu::Complete,
        nu::External,
    };

    // -- The host's bridges
    host.register(working_set, sink);
}

// endregion: --- Surface
