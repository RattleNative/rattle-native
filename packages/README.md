# npm type packages

This directory holds the manifests and READMEs for two npm packages:

- [`@rattlenative/core`](https://www.npmjs.com/package/@rattlenative/core): the TypeScript declarations in [`tsx/rsh.d.ts`](../tsx/rsh.d.ts).
- [`@rattlenative/ui`](https://www.npmjs.com/package/@rattlenative/ui): the styled components in [`tsx/ui.tsx`](../tsx/ui.tsx), with declarations emitted from it.

The packages contain types only. The Rattle compiler still resolves both imports from this checkout, so apps build without them. They give editors type checking and completion outside the repository.

## Build and check

```sh
npm ci
npm run packages
```

The script assembles both packages in `target/npm/core` and `target/npm/ui`, copying `LICENSE` and the sources from `tsx/`. It then installs them in a scratch `node_modules` and type-checks the README examples and every app in `examples/`, with both `Bundler` and `NodeNext` module resolution. CI runs the same script.

## Release

1. Bump `version` in `packages/core/package.json` and `packages/ui/package.json`. Keep `@rattlenative/ui`'s dependency on `@rattlenative/core` at `^` plus the core version; the build fails otherwise.
2. Run `npm run packages`.
3. Publish core first, then ui. The account uses two-factor authentication, so each publish takes a one-time password.

```sh
npm publish --access public ./target/npm/core --otp <code>
npm publish --access public ./target/npm/ui --otp <code>
```
