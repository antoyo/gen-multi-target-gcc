// Phase p10: user-facing documentation. The multi-target interface
// lands in the manuals: --target=, -fmulti-target= and
// -print-multi-targets in invoke.texi, the configure options in
// install.texi, and the plugin ABI statement in plugins.texi.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct Documentation;

impl Phase for Documentation {
    fn id(&self) -> &'static str {
        "p10-docs"
    }

    fn title(&self) -> &'static str {
        "Documentation"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![
            user_documentation_commit(),
            plugin_abi_test_commit(),
        ])
    }
}

/// Commit 1: the user-facing manuals. invoke.texi documents the
/// driver surface (--target=, -fmulti-target=, -print-multi-targets,
/// the PCH/LTO limits), install.texi the configure surface
/// (--with-mt-as-<tag>= next to --with-as), and plugins.texi the
/// plugin ABI statement the plan calls for.
fn user_documentation_commit() -> CommitPlan {
    let overall_summary = Edit::Anchored {
        file: "gcc/doc/invoke.texi".into(),
        anchor: Anchor::once(
            "p10c1-overall-summary",
            concat!(
                "-v  -###  --help@r{[}=@var{class}@r{[},@dots{}\
                 @r{]]}  --target-help  --version\n",
                "-pass-exit-codes  -pipe  -wrapper\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "-v  -###  --help@r{[}=@var{class}@r{[},@dots{}\
                 @r{]]}  --target-help  --version\n",
                "-pass-exit-codes  -pipe  -wrapper\n",
                "--target=@var{triple}  -fmulti-target=@var{triple}\n",
            )
            .to_string(),
        ),
    };

    let overall_body = Edit::Anchored {
        file: "gcc/doc/invoke.texi".into(),
        anchor: Anchor::once(
            "p10c1-overall-body",
            concat!(
                "This invokes all subprograms of @command{gcc} \
                 under\n",
                "@samp{gdb --args}, thus the invocation of \
                 @command{cc1} is\n",
                "@samp{gdb --args cc1 @dots{}}.\n",
                "\n",
                "@opindex ffile-prefix-map\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "This invokes all subprograms of @command{gcc} \
                 under\n",
                "@samp{gdb --args}, thus the invocation of \
                 @command{cc1} is\n",
                "@samp{gdb --args cc1 @dots{}}.\n",
                "\n",
                "@opindex target\n",
                "@item --target=@var{triple}\n",
                "Select the target of this invocation of a \
                 multi-target compiler.  A\n",
                "compiler configured with \
                 @option{--enable-multi-target=} builds\n",
                "secondary targets into the same programs; the \
                 configured target\n",
                "remains the default, and @option{--target=} \
                 selects it or any\n",
                "secondary by its triplet.  An unknown triplet is \
                 rejected with an\n",
                "error listing the targets built in; a \
                 single-target compiler does\n",
                "not accept the option at all.\n",
                "\n",
                "Under a secondary selection the driver uses the \
                 selected target's\n",
                "specs, and @option{-m} options pass through it \
                 untouched, to be\n",
                "accepted or rejected by the selected target's own \
                 option tables.\n",
                "@option{-dumpmachine}, @option{-print-prog-name} \
                 and the program\n",
                "search directories follow the selection, and the \
                 assembler is the\n",
                "selected target's cross assembler: @file{as} from \
                 the target's\n",
                "tool directories, @file{@var{triple}-as} in \
                 @env{PATH}, or the\n",
                "assembler named by \
                 @option{--with-mt-as-@var{tag}=} at configure\n",
                "time.  Compiling with @option{-S} needs no \
                 assembler at all;\n",
                "assembling without any reports an error naming \
                 the missing tool.\n",
                "\n",
                "Linking follows the same pattern: the selected \
                 target's linker\n",
                "specs provide the linker emulation and the \
                 dynamic linker, and\n",
                "the linker is searched for like the assembler.  \
                 The driver\n",
                "routes only text — the startup files and \
                 libraries of a foreign\n",
                "target come from the directories you supply with \
                 @option{-B}\n",
                "and @option{--sysroot}, as with any cross \
                 compiler.\n",
                "\n",
                "Precompiled headers and @option{-flto} are not \
                 supported under a\n",
                "secondary selection.\n",
                "\n",
                "@opindex fmulti-target\n",
                "@item -fmulti-target=@var{triple}\n",
                "Select the target backend inside the compiler \
                 proper.  This is the\n",
                "internal form the driver generates from \
                 @option{--target=}; there\n",
                "is normally no reason to use it directly.\n",
                "\n",
                "@opindex ffile-prefix-map\n",
            )
            .to_string(),
        ),
    };

    let developer_summary_short = Edit::Anchored {
        file: "gcc/doc/invoke.texi".into(),
        anchor: Anchor::once(
            "p10c1-developer-summary-short",
            concat!(
                "-print-multi-directory  -print-multi-lib  \
                 -print-multi-os-directory\n",
                "-print-multiarch\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "-print-multi-directory  -print-multi-lib  \
                 -print-multi-os-directory\n",
                "-print-multi-targets  -print-multiarch\n",
            )
            .to_string(),
        ),
    };

    let developer_summary_long = Edit::Anchored {
        file: "gcc/doc/invoke.texi".into(),
        anchor: Anchor::once(
            "p10c1-developer-summary-long",
            concat!(
                "--print-multi-directory  --print-multi-lib  \
                 --print-multi-os-directory\n",
                "--print-multiarch  \
                 --print-prog-name=@var{program}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "--print-multi-directory  --print-multi-lib  \
                 --print-multi-os-directory\n",
                "--print-multi-targets  --print-multiarch\n",
                "--print-prog-name=@var{program}\n",
            )
            .to_string(),
        ),
    };

    let developer_body = Edit::Anchored {
        file: "gcc/doc/invoke.texi".into(),
        anchor: Anchor::once(
            "p10c1-developer-body",
            concat!(
                "@opindex print-multiarch\n",
                "@item -print-multiarch\n",
                "@itemx --print-multiarch\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "@opindex print-multi-targets\n",
                "@item -print-multi-targets\n",
                "@itemx --print-multi-targets\n",
                "Print the targets built into a multi-target \
                 compiler, one triplet\n",
                "per line with the configured target first.  A \
                 single-target\n",
                "compiler does not accept the option.\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let install_with_mt_as = Edit::Anchored {
        file: "gcc/doc/install.texi".into(),
        anchor: Anchor::once(
            "p10c1-install-with-mt-as",
            concat!(
                "@item --with-ld=@var{pathname}\n",
                "Same as @uref{#with-as,,@option{--with-as}}\n",
                "but for the linker.\n",
                "\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "@item --with-ld=@var{pathname}\n",
                "Same as @uref{#with-as,,@option{--with-as}}\n",
                "but for the linker.\n",
                "\n",
                "@item --with-mt-as-@var{tag}=@var{pathname}\n",
                "In a compiler configured with \
                 @option{--enable-multi-target=},\n",
                "specify the assembler the driver runs when the \
                 secondary target\n",
                "tagged @var{tag} is selected; the tag is the \
                 leading component of\n",
                "the target triplet (for example \
                 @option{--with-mt-as-m68k=} for\n",
                "@samp{m68k-unknown-linux-gnu}).  Without the \
                 override, the driver\n",
                "looks for @file{as} in the selected target's tool \
                 directories and\n",
                "for @file{@var{triple}-as} in @env{PATH}.\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let plugins_menu = Edit::Anchored {
        file: "gcc/doc/plugins.texi".into(),
        anchor: Anchor::once(
            "p10c1-plugins-menu",
            concat!(
                "* Plugins tracking::     Keeping track of \
                 available passes.\n",
                "* Plugins building::     How can we build a \
                 plugin.\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "* Plugins tracking::     Keeping track of \
                 available passes.\n",
                "* Plugins multi-target:: Plugins in a \
                 multi-target compiler.\n",
                "* Plugins building::     How can we build a \
                 plugin.\n",
            )
            .to_string(),
        ),
    };

    let plugins_section = Edit::Anchored {
        file: "gcc/doc/plugins.texi".into(),
        anchor: Anchor::once(
            "p10c1-plugins-section",
            concat!(
                "@node Plugins building\n",
                "@section Building GCC plugins\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "@node Plugins multi-target\n",
                "@section Plugins in a multi-target compiler\n",
                "@cindex plugins, multi-target\n",
                "\n",
                "A compiler built with \
                 @option{--enable-multi-target=} keeps the\n",
                "plugin API source-compatible: @code{targetm} \
                 remains the name\n",
                "through which the active target's hooks are \
                 reached (it becomes a\n",
                "reference through a pointer rather than a global \
                 structure), and\n",
                "structures whose layout depends on the target use \
                 the superset\n",
                "layout shared by every target built in.  The \
                 plugin contract is\n",
                "otherwise unchanged: one invocation of the \
                 compiler serves exactly\n",
                "one target, so a plugin observes a single active \
                 target for the\n",
                "whole compilation.\n",
                "\n",
                "Plugins are, however, binary-incompatible between \
                 multi-target and\n",
                "single-target builds of the same release, exactly \
                 as between any\n",
                "two differently configured builds:\n",
                "@code{plugin_default_version_check} compares the \
                 configuration\n",
                "arguments, which include \
                 @option{--enable-multi-target}, so a\n",
                "mismatched plugin is rejected at load time with \
                 no further\n",
                "provision.  A plugin that needs one port's \
                 internal headers\n",
                "compiles against that target's context by adding \
                 the\n",
                "@file{mt-@var{tag}} directory of the build tree \
                 to its include\n",
                "path.\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            overall_summary,
            overall_body,
            developer_summary_short,
            developer_summary_long,
            developer_body,
            install_with_mt_as,
            plugins_menu,
            plugins_section,
        ],
        log: vec![
            LogEntry::new(
                "gcc/doc/invoke.texi",
                Some("Overall Options"),
                "Document --target= and -fmulti-target=.",
            ),
            LogEntry::new(
                "gcc/doc/invoke.texi",
                Some("Developer Options"),
                "Document -print-multi-targets.",
            ),
            LogEntry::new(
                "gcc/doc/install.texi",
                None,
                "Document --with-mt-as-<tag>=.",
            ),
            LogEntry::new(
                "gcc/doc/plugins.texi",
                Some("Plugins multi-target"),
                "New section.",
            ),
        ],
    };

    CommitPlan {
        slug: "p10-docs/1-user-docs".into(),
        title: "doc: document the multi-target interface".into(),
        body: vec![
            "The multi-target interface lands in the manuals. \
             invoke.texi documents --target= — selection, the \
             unknown-triplet error, option text routing to the \
             selected target's tables, the tool search including \
             the cross assembler order, and the precompiled-header \
             and -flto limits — alongside -fmulti-target=, the \
             internal form the driver generates, and \
             -print-multi-targets with the -print-multi-* family. \
             install.texi gains --with-mt-as-<tag>= next to \
             --with-as and --with-ld. plugins.texi states the \
             plugin ABI: source-compatible (targetm through a \
             pointer, superset layouts, one active target per \
             invocation as before), binary-incompatible with \
             single-target builds of the same release exactly as \
             between any two differently configured builds — \
             plugin_default_version_check already compares the \
             configuration arguments, which include \
             --enable-multi-target, so mismatches are rejected at \
             load time with no new code.",
        ]
        .into_iter()
        .map(|paragraph| paragraph.to_string())
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 2: the plugin ABI test the plan gates p10 on. A plugin
/// that records the address of targetm and a hook value at start
/// and rechecks them at finish: reachable under the usual name,
/// answering, and one stable target per invocation — under any
/// build, single- or multi-target.
fn plugin_abi_test_commit() -> CommitPlan {
    let new_plugin = Edit::NewFile {
        path: "gcc/testsuite/gcc.dg/plugin/multi_target_plugin.cc"
            .into(),
        contents: include_str!(
            "../../templates/gcc/testsuite/multi_target_plugin.cc"
        )
        .to_string(),
    };
    let new_test = Edit::NewFile {
        path: "gcc/testsuite/gcc.dg/plugin/multi-target-abi-1.c"
            .into(),
        contents: include_str!(
            "../../templates/gcc/testsuite/multi-target-abi-1.c"
        )
        .to_string(),
    };
    let register_test = Edit::Anchored {
        file: "gcc/testsuite/gcc.dg/plugin/plugin.exp".into(),
        anchor: Anchor::once(
            "p10c2-plugin-list",
            "    { selfassign.cc self-assign-test-1.c \
             self-assign-test-2.c } \\\n",
        ),
        operation: Operation::InsertAfter(
            "    { multi_target_plugin.cc multi-target-abi-1.c } \
             \\\n"
                .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![new_plugin, new_test, register_test],
        log: vec![
            LogEntry::new(
                "gcc/testsuite/gcc.dg/plugin/multi_target_plugin.cc",
                None,
                "New test plugin.",
            ),
            LogEntry::new(
                "gcc/testsuite/gcc.dg/plugin/multi-target-abi-1.c",
                None,
                "New test.",
            ),
            LogEntry::new(
                "gcc/testsuite/gcc.dg/plugin/plugin.exp",
                None,
                "Register them.",
            ),
        ],
    };

    CommitPlan {
        slug: "p10-docs/2-plugin-abi-test".into(),
        title: "testsuite: exercise the multi-target plugin contract"
            .into(),
        body: vec![
            "The documented plugin contract gets its test. The \
             plugin records the address of targetm and the value of \
             one of its hooks when the unit starts and rechecks \
             both when compilation finishes: targetm stays \
             reachable under its usual name — through the active \
             target's pointer in a multi-target build, as the \
             global structure otherwise — its hooks answer, and \
             one invocation observes exactly one target \
             throughout. The test is deliberately \
             configuration-agnostic: it must pass identically \
             under a single-target build, where the contract is \
             the status quo, and under a multi-target build, where \
             it is the documented ABI statement.",
        ]
        .into_iter()
        .map(|paragraph| paragraph.to_string())
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
