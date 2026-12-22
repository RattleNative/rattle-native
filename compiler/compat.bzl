"""Preserve the old executable path for scripts that read bazel-bin directly."""

def _legacy_compiler_impl(ctx):
    # A Bazel alias alone would only produce bazel-bin/compiler/rtnc.
    # Copy the published executable without compiling a second Rattle program.
    compiler = ctx.executable.compiler
    output = ctx.actions.declare_file(ctx.label.name)
    ctx.actions.run_shell(
        inputs = [compiler],
        outputs = [output],
        arguments = [compiler.path, output.path],
        command = 'cp "$1" "$2"',
        mnemonic = "LegacyCompilerCopy",
    )
    return [DefaultInfo(executable = output)]

legacy_compiler = rule(
    implementation = _legacy_compiler_impl,
    attrs = {"compiler": attr.label(mandatory = True, executable = True, cfg = "target")},
    executable = True,
)
