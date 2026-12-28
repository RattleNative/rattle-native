# @rattlenative/ui

Styled components for [Rattle Native](https://github.com/RattleNative/rattle-native) TSX: `Button`, `Card`, `Badge`, `Input`, `Checkbox`, `Progress`, `Dialog`, `Popover`, `Select`, `Tooltip`, `DropdownMenu`, `Combobox`, `Command`, and `DataTable`.

Each component is a static style declaration made with `styled()` and Tailwind classes. The Rattle compiler resolves the styles at build time, so nothing runs in JavaScript. The package ships its source, `ui.tsx`, alongside the type declarations, so you can copy it into your app and edit the styles.

```sh
npm install --save-dev @rattlenative/ui
```

```tsx
import { App, Row, signal } from "@rattlenative/core";
import { Button, Card, CardTitle, Input } from "@rattlenative/ui";

const name = signal("Desktop preview");

export default (
  <App title="Release checklist">
    <Card key="release">
      <CardTitle>Release details</CardTitle>
      <Row className="gap-2">
        <Input key="name" bind={name} placeholder="Release name" />
        <Button key="clear" variant="outline" onClick={() => name.clear()}>Clear</Button>
      </Row>
    </Card>
  </App>
);
```

To build and run apps, follow the [quick start](https://github.com/RattleNative/rattle-native#quick-start).

## License

Apache-2.0
