# @rattlenative/core

TypeScript declarations for [Rattle Native](https://github.com/RattleNative/rattle-native), an experimental framework for building native desktop apps in TSX. The Rattle compiler turns TSX into a native app with a Rust runtime: no JavaScript engine and no web view.

This package contains **types only**. There is no JavaScript implementation: the Rattle compiler reads these imports at build time. Install it to get type checking and completion in your editor.

```sh
npm install --save-dev @rattlenative/core
```

```tsx
import { App, Button, Column, Text, signal } from "@rattlenative/core";

const count = signal(0);

export default (
  <App title="Counter">
    <Column>
      <Text>{count.value}</Text>
      <Button onClick={() => count.set(count.value + 1)}>Add one</Button>
    </Column>
  </App>
);
```

Use `"jsx": "preserve"` in `tsconfig.json`. To build and run apps, follow the [quick start](https://github.com/RattleNative/rattle-native#quick-start).

Styled components live in [`@rattlenative/ui`](https://www.npmjs.com/package/@rattlenative/ui).

## License

Apache-2.0
