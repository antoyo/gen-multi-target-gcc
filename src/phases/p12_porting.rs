// Phase p12: the internals manual and the porting guide. The
// architecture the series built — union surface, per-target blobs,
// descriptor, registry, routing, selection — lands in gccint as
// doc/multi-target.texi, followed by the multi_target_ready porting
// checklist and the producer v1 -> v2 migration contract.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct Porting;

impl Phase for Porting {
    fn id(&self) -> &'static str {
        "p12-porting"
    }

    fn title(&self) -> &'static str {
        "Porting guide"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![
            internals_manual_commit(),
            porting_checklist_commit(),
        ])
    }
}

/// Commit 1: the internals manual. doc/multi-target.texi describes
/// the as-built architecture for maintainers — configuration capture,
/// the union surface and its layout rule, per-target blobs and
/// renames, the backend descriptor, activation, host routing,
/// options, driver and jit selection, the identity gates, and what
/// stays fenced. gccint gains the chapter between Plugins and LTO.
fn internals_manual_commit() -> CommitPlan {
    let manual = Edit::NewFile {
        path: "gcc/doc/multi-target.texi".into(),
        contents: include_str!(
            "../../templates/gcc/doc/multi-target.texi"
        )
        .to_string(),
    };

    let gccint_menu = Edit::Anchored {
        file: "gcc/doc/gccint.texi".into(),
        anchor: Anchor::once(
            "p12c1-gccint-menu",
            concat!(
                "* Plugins::         Extending the compiler with \
                 plugins.\n",
                "* LTO::             Using Link-Time Optimization.\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "* Plugins::         Extending the compiler with \
                 plugins.\n",
                "* Multi-Target::    Building several targets into \
                 one compiler.\n",
                "* LTO::             Using Link-Time Optimization.\n",
            )
            .to_string(),
        ),
    };

    let gccint_include = Edit::Anchored {
        file: "gcc/doc/gccint.texi".into(),
        anchor: Anchor::once(
            "p12c1-gccint-include",
            concat!(
                "@include plugins.texi\n",
                "@include lto.texi\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "@include plugins.texi\n",
                "@include multi-target.texi\n",
                "@include lto.texi\n",
            )
            .to_string(),
        ),
    };

    let makefile_texi_list = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p12c1-makefile-texi-list",
            "\t params.texi specs.texi ifn.texi\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\t params.texi specs.texi ifn.texi \\\n",
                "\t multi-target.texi\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![manual, gccint_menu, gccint_include,
                    makefile_texi_list],
        log: vec![
            LogEntry::new(
                "gcc/doc/multi-target.texi",
                None,
                "New file.",
            ),
            LogEntry::new(
                "gcc/doc/gccint.texi",
                None,
                "Add the Multi-Target chapter to the menu and the \
                 includes.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                None,
                "Add multi-target.texi to TEXI_GCCINT_FILES.",
            ),
        ],
    };

    CommitPlan {
        slug: "p12-porting/1-internals-manual".into(),
        title: "doc: describe the multi-target internals".into(),
        body: vec![
            "The internals of a multi-target build live in several \
             places — configure captures, generator renames, the \
             union mode tables, the backend descriptor and registry, \
             the defaults.h routing, the driver's spec capture, the \
             jit switching support — and a maintainer touching any \
             of them needs the shape of the whole. doc/multi-target \
             .texi describes the as-built architecture: how a tag's \
             configuration is captured, what the shared surface may \
             and may not depend on (with the one-layout rule and its \
             global_rtl precedent spelled out), what a backend \
             descriptor carries, what activation installs and why \
             repeated activation in one process is safe, how host \
             code reads the active target, and which behaviors are \
             deliberately fenced. The chapter sits between Plugins \
             and LTO in gccint.",
        ]
        .into_iter()
        .map(|paragraph| paragraph.to_string())
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 2: the porting checklist and the producer contract. The
/// manual gains the multi_target_ready checklist — what a port must
/// satisfy, item by item, each tied to the mechanism that depends on
/// it — and the producer v1 -> v2 migration contract the plan
/// requires to be documented in-series.
fn porting_checklist_commit() -> CommitPlan {
    let chapter_menu = Edit::Anchored {
        file: "gcc/doc/multi-target.texi".into(),
        anchor: Anchor::once(
            "p12c2-chapter-menu",
            "* Multi-target limitations::    What is fenced or \
             deferred.\n",
        ),
        operation: Operation::Replace(
            concat!(
                "* Multi-target limitations::    What is fenced or \
                 deferred.\n",
                "* Multi-target porting::        Making a port \
                 multi-target ready.\n",
                "* Multi-target producer::      The blob contract \
                 and version two.\n",
            )
            .to_string(),
        ),
    };

    let sections = Edit::Anchored {
        file: "gcc/doc/multi-target.texi".into(),
        anchor: Anchor::once(
            "p12c2-sections",
            concat!(
                "@item\n",
                "RTL dump cosmetics (register and unspec \
                 @emph{names}) print through\n",
                "the host's tables; the numbers are the active \
                 target's.\n",
                "@end itemize\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "@item\n",
                "RTL dump cosmetics (register and unspec \
                 @emph{names}) print through\n",
                "the host's tables; the numbers are the active \
                 target's.\n",
                "@end itemize\n",
                "\n",
                "@node Multi-target porting\n",
                "@section Making a port multi-target ready\n",
                "@findex multi_target_ready\n",
                "\n",
                "A port declares readiness by setting \
                 @code{multi_target_ready=yes} in\n",
                "its @file{config.gcc} case; \
                 @option{--enable-multi-target} without an\n",
                "argument then includes it, and naming its triple \
                 explicitly works.\n",
                "Work through this checklist first --- each item \
                 names the mechanism\n",
                "that depends on it:\n",
                "\n",
                "@enumerate\n",
                "@item\n",
                "@emph{Namespace hygiene.}  Every symbol the port's \
                 objects export\n",
                "must carry the port's prefix; generated symbols \
                 are renamed by the\n",
                "build, but a legacy unprefixed port export \
                 collides with another\n",
                "blob or the host.  Rename such exports in \
                 standalone prep commits;\n",
                "@code{mt-check-symbols} is the tripwire.\n",
                "\n",
                "@item\n",
                "@emph{Headers that re-enter.}  The port's \
                 @file{tm.h} chain must\n",
                "compile inside the per-tag context that \
                 @file{mt-config-@var{tag}.sh}\n",
                "reconstructs, and its spec macros must be \
                 self-contained: a spec\n",
                "that composes with driver-private fragments needs \
                 those fragments\n",
                "hoisted into @file{driver-spec-macros.h}, as the \
                 PIE block was.\n",
                "\n",
                "@item\n",
                "@emph{The one-layout rule.}  Audit the port's \
                 macro values against\n",
                "every conditional layout in shared headers: a \
                 value that collapses\n",
                "an enumeration or changes a structure's shape \
                 (aliased pointer\n",
                "registers, an unusual @code{FIRST_PSEUDO_REGISTER}, \
                 a wide\n",
                "@code{CUMULATIVE_ARGS}) must be absorbed by the \
                 union surface ---\n",
                "distinct slots, runtime aliasing, superset maxima \
                 --- never by a\n",
                "divergent per-surface layout \
                 (@pxref{Multi-target union surface}).\n",
                "\n",
                "@item\n",
                "@emph{Descriptor coverage.}  A target macro needs \
                 work if and only\n",
                "if a non-@code{IN_TARGET_CODE} object's contents \
                 depend on it.  If\n",
                "the port defines a host-visible macro no enabled \
                 port defined\n",
                "before, extend the descriptor with a captured \
                 callable or scalar\n",
                "and route it in @file{defaults.h}; a macro only \
                 the port itself\n",
                "reads needs nothing.\n",
                "\n",
                "@item\n",
                "@emph{Garbage-collected port state.}  \
                 @code{machine_function}\n",
                "markers come from the port's @code{target_gtfiles} \
                 through the\n",
                "plugin-style @command{gengtype} run; ownership and \
                 marking are\n",
                "handled centrally.  Port statics live in the \
                 registered root\n",
                "tables and must tolerate staying registered while \
                 another target\n",
                "is active.\n",
                "\n",
                "@item\n",
                "@emph{Inserted passes.}  A secondary's \
                 @file{@var{port}-passes.def}\n",
                "passes are not woven into the pass list; if the \
                 port's code\n",
                "quality depends on them, that limitation must be \
                 acceptable for\n",
                "the intended use, or the weaving generalized \
                 first.\n",
                "\n",
                "@item\n",
                "@emph{Tools and testsuite.}  Build a reference \
                 cross compiler from\n",
                "the same sources for golden comparisons; add the \
                 port's tag to the\n",
                "@code{multi_target} effective-target checks; \
                 provide cross binutils\n",
                "or the @code{--with-mt-as-@var{tag}=} override \
                 where assembling is\n",
                "to be tested.\n",
                "\n",
                "@item\n",
                "@emph{Certification.}  Three gates, in order: a \
                 build without\n",
                "@option{--enable-multi-target} stays \
                 byte-identical; the\n",
                "multi-target build bootstraps with the port \
                 enabled; the port's\n",
                "output under selection is instruction-identical \
                 to the reference\n",
                "cross at @option{-O0} and @option{-O2} on \
                 representative input.\n",
                "@end enumerate\n",
                "\n",
                "@node Multi-target producer\n",
                "@section The blob contract and version two\n",
                "\n",
                "The interface between a target's blob and the rest \
                 of the compiler\n",
                "is deliberately narrow, so the way blobs are \
                 @emph{produced} can\n",
                "change without touching consumers:\n",
                "\n",
                "@itemize @bullet\n",
                "@item\n",
                "A blob exports only its descriptor surface; the \
                 @command{nm} audit\n",
                "enforces it.\n",
                "\n",
                "@item\n",
                "Descriptor fields use only core-header types; no \
                 per-target\n",
                "compile-time constant is visible to a consumer.\n",
                "@end itemize\n",
                "\n",
                "Version one --- the present producer --- runs the \
                 generators once\n",
                "per target and renames their outputs.  Version two \
                 makes the\n",
                "generators target-aware: a generator emits one \
                 merged,\n",
                "target-indexed table for all enabled targets in a \
                 single run.  The\n",
                "contract above makes the migration incremental: \
                 one generator's\n",
                "N-run rule can be swapped for a merged run while \
                 every other\n",
                "generator stays N-run, and neither consumers nor \
                 the registry\n",
                "change.  Per-target pattern elision through \
                 @command{gencondmd} is\n",
                "preserved either way.\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![chapter_menu, sections],
        log: vec![
            LogEntry::new(
                "gcc/doc/multi-target.texi",
                None,
                "Add the porting checklist and the producer \
                 contract.",
            ),
        ],
    };

    CommitPlan {
        slug: "p12-porting/2-porting-checklist".into(),
        title: "doc: add the multi-target porting checklist".into(),
        body: vec![
            "Ports opt into multi-target builds by declaring \
             multi_target_ready in config.gcc, and the declaration \
             is a promise about the port's shape: prefixed exports, \
             headers that compile in a captured context, macro \
             values that no shared layout depends on, descriptor \
             coverage for anything host code reads. The manual now \
             walks a port maintainer through that checklist, each \
             item tied to the mechanism that depends on it and to \
             the identity gates that certify the result. The blob \
             contract closes the chapter: what a blob may export \
             and what its fields may reference, and how that \
             narrowness lets the producer move from N generator \
             runs with renames to merged target-indexed tables one \
             generator at a time, without consumers or the registry \
             ever changing.",
        ]
        .into_iter()
        .map(|paragraph| paragraph.to_string())
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
