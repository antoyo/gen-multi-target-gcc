//! Phase p01-configure: `--enable-multi-target` configure plumbing.
//!
//! Commit 1 introduces the per-port opt-in flag `multi_target_ready` in
//! config.gcc: documented, initialized to no, and set to yes for the three
//! prototype ports (i386, aarch64, m68k). Nothing reads it yet — the
//! upcoming --enable-multi-target configure option validates requested
//! secondary targets against it, and `=all`/bare enables every ready port.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct ConfigurePlumbing;

impl Phase for ConfigurePlumbing {
    fn id(&self) -> &'static str {
        "p01-configure"
    }

    fn title(&self) -> &'static str {
        "--enable-multi-target configure plumbing"
    }

    fn plan(&self, config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![multi_target_ready_commit(), enable_option_commit(config)])
    }
}

/// The configure.ac block implementing --enable-multi-target.
const CONFIGURE_AC_BLOCK: &str = r#"# Support --enable-multi-target: build additional targets into the
# compiler, selectable at run time.  The argument is a comma-separated
# list of secondary target triplets, or "all" (also the meaning of a
# bare --enable-multi-target) for every port that declares
# multi_target_ready=yes in config.gcc.
AC_ARG_ENABLE(multi-target,
[AS_HELP_STRING([--enable-multi-target=LIST],
		[build the comma-separated LIST of secondary targets into
		 the compiler; "all" selects every multi-target-ready port])],
[], [enable_multi_target=no])

# Probe config.gcc for a secondary target in a pristine subshell.
# Per-target configure defaults such as --with-arch (passed down by the
# top level for the primary target) must not leak into the probe, where
# the other port would reject them and exit.  An unsupported target
# exits the subshell before the echo and so yields an empty answer.
mt_probe_ready () {
  ( for mt_variable in `set | sed -n 's/^\(with_@<:@a-zA-Z0-9_@:>@*\)=.*/\1/p'`; do
      unset $mt_variable
    done
    target=$1
    . ${srcdir}/config.gcc >/dev/null 2>&1
    echo $multi_target_ready )
}

multi_target_triples=
if test x"$enable_multi_target" != xno; then
  case $enable_multi_target in
    yes | all)
      mt_list=$multi_target_all_triples
      ;;
    *)
      mt_list=`echo $enable_multi_target | sed -e 's/,/ /g'`
      ;;
  esac
  for mt_triple in $mt_list; do
    mt_canonical=`$SHELL ${srcdir}/../config.sub $mt_triple` ||
      AC_MSG_ERROR([--enable-multi-target: invalid triplet $mt_triple])
    mt_ready=`mt_probe_ready $mt_canonical`
    if test x"$mt_ready" != xyes; then
      AC_MSG_ERROR([--enable-multi-target: $mt_canonical is not multi-target ready])
    fi
    case " $multi_target_triples " in
      *" $mt_canonical "*) ;;
      *) multi_target_triples="$multi_target_triples $mt_canonical" ;;
    esac
  done
  multi_target_triples=`echo $multi_target_triples`
fi

mt_count=0
for mt_triple in $multi_target_triples; do
  mt_count=`expr $mt_count + 1`
done
AC_DEFINE_UNQUOTED(ENABLE_MULTI_TARGET, $mt_count,
[Define to the number of secondary targets built into the compiler,
 0 in a single-target build.])
AC_SUBST(multi_target_triples)
if test $mt_count -gt 0; then
  AC_MSG_NOTICE([building secondary targets: $multi_target_triples])
fi

"#;

/// The install.texi documentation entry.
const INSTALL_TEXI_ENTRY: &str = "@item --enable-multi-target=@var{list}\n\
Build the given comma-separated list of secondary target triplets into\n\
the compiler in addition to the configured target, selectable at run\n\
time.  Each secondary target must be declared multi-target ready by\n\
@file{config.gcc}.  The value @samp{all} (also the meaning of a bare\n\
@option{--enable-multi-target}) selects every multi-target-ready port.\n\
The default is disabled, which builds the usual single-target compiler.\n\
\n";

fn enable_option_commit(config: &Config) -> CommitPlan {
    // The representative triplet list feeding --enable-multi-target=all.
    let document_list = Edit::Anchored {
        file: "gcc/config.gcc".into(),
        anchor: Anchor::once(
            "p01c2-config-gcc-doc",
            "#\t\t\tDefaults to no.\n#\n",
        ),
        operation: Operation::InsertAfter(
            "#  multi_target_all_triples\n\
             #\t\t\tOne representative target triplet per multi-target-ready\n\
             #\t\t\tport, used to expand --enable-multi-target=all.\n\
             #\n"
                .to_string(),
        ),
    };
    let add_list = Edit::Anchored {
        file: "gcc/config.gcc".into(),
        anchor: Anchor::once("p01c2-config-gcc-list", "multi_target_ready=no\n"),
        operation: Operation::InsertAfter(
            "multi_target_all_triples=\"x86_64-pc-linux-gnu aarch64-unknown-linux-gnu m68k-unknown-linux-gnu\"\n"
                .to_string(),
        ),
    };

    let add_option = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p01c2-configure-ac-option",
            "# Say what files are being used for the output code and MD file.\n",
        ),
        operation: Operation::InsertBefore(CONFIGURE_AC_BLOCK.to_string()),
    };

    let document_option = Edit::Anchored {
        file: "gcc/doc/install.texi".into(),
        anchor: Anchor::once("p01c2-install-texi", "@item --enable-multiarch\n"),
        operation: Operation::InsertBefore(INSTALL_TEXI_ENTRY.to_string()),
    };

    let autoheader = config.autoconf269.replace("autoconf", "autoheader");
    let regenerate_configure = Edit::Command {
        working_directory: "gcc".into(),
        program: config.autoconf269.clone(),
        arguments: vec![],
    };
    let regenerate_config_in = Edit::Command {
        working_directory: "gcc".into(),
        program: autoheader,
        arguments: vec![],
    };

    let transform = Transform {
        edits: vec![
            document_list,
            add_list,
            add_option,
            document_option,
            regenerate_configure,
            regenerate_config_in,
        ],
        log: vec![
            LogEntry::new(
                "gcc/config.gcc",
                Some("multi_target_all_triples"),
                "New output variable listing one representative triplet per \
                 multi-target-ready port.",
            ),
            LogEntry::new(
                "gcc/configure.ac",
                None,
                "Add --enable-multi-target: canonicalize and validate the \
                 requested secondary targets against multi_target_ready, \
                 define ENABLE_MULTI_TARGET to their number and substitute \
                 multi_target_triples.",
            ),
            crate::changelog::regenerate_entry("gcc/configure"),
            crate::changelog::regenerate_entry("gcc/config.in"),
            LogEntry::new(
                "gcc/doc/install.texi",
                None,
                "Document --enable-multi-target.",
            ),
        ],
    };

    CommitPlan {
        slug: "p01-configure/02-enable-option".into(),
        title: "configure: Add --enable-multi-target".into(),
        body: vec![
            "The option accepts a comma-separated list of secondary target \
             triplets (or \"all\", also the meaning of the bare form, for \
             every multi-target-ready port). Each triplet is canonicalized \
             with config.sub and validated by sourcing config.gcc in a \
             subshell and checking multi_target_ready. The number of enabled \
             secondary targets lands in ENABLE_MULTI_TARGET (0 in the default \
             single-target configuration, keeping those builds unchanged) and \
             the list is substituted as multi_target_triples for use by the \
             upcoming build machinery."
                .to_string(),
        ],
        transforms: vec![transform],
    }
}

fn multi_target_ready_commit() -> CommitPlan {
    let file = "gcc/config.gcc";

    // Documentation in the output-variables comment block.
    let document = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once(
            "p01-config-gcc-doc-block",
            "# The following variables are used in each case-construct to build up the\n\
             # outgoing variables:\n",
        ),
        operation: Operation::InsertBefore(
            "#  multi_target_ready\tSet to yes if the port can be included as a\n\
             #\t\t\tsecondary target of a multi-target compiler.\n\
             #\t\t\tDefaults to no.\n\
             #\n"
                .to_string(),
        ),
    };

    // Initialization in the defaults block.
    let initialize = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once("p01-config-gcc-init", "target_gtfiles=\n"),
        operation: Operation::InsertAfter("multi_target_ready=no\n".to_string()),
    };

    // Prototype ports opt in (cpu_type case arms).
    let aarch64 = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once(
            "p01-config-gcc-aarch64",
            "aarch64*-*-*)\n\tcpu_type=aarch64\n",
        ),
        operation: Operation::InsertAfter("\tmulti_target_ready=yes\n".to_string()),
    };
    let i386 = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once(
            "p01-config-gcc-i386",
            "i[34567]86-*-* | x86_64-*-*)\n\tcpu_type=i386\n",
        ),
        operation: Operation::InsertAfter("\tmulti_target_ready=yes\n".to_string()),
    };
    let m68k = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once(
            "p01-config-gcc-m68k",
            "m68k-*-*)\n\textra_headers=math-68881.h\n",
        ),
        operation: Operation::InsertAfter("\tmulti_target_ready=yes\n".to_string()),
    };

    let transform = Transform {
        edits: vec![document, initialize, aarch64, i386, m68k],
        log: vec![LogEntry::new(
            file,
            Some("multi_target_ready"),
            "New output variable, documented and initialized to no; \
             set to yes for aarch64, i386 and m68k.",
        )],
    };

    CommitPlan {
        slug: "p01-configure/01-multi-target-ready".into(),
        title: "config.gcc: Add the multi_target_ready output variable".into(),
        body: vec![
            "Ports opt in to being buildable as a secondary target of a \
             multi-target compiler by setting multi_target_ready=yes in their \
             cpu_type entry. Nothing reads the variable yet; the upcoming \
             --enable-multi-target configure option will validate requested \
             secondary targets against it, and --enable-multi-target=all will \
             enable every ready port. The initial set covers the prototype \
             ports: aarch64, i386 and m68k."
                .to_string(),
        ],
        transforms: vec![transform],
    }
}
