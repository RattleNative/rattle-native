import { App, Button, Column, Input, Text, signal } from "@rattlenative/core";

const name = signal("");

export default (
  <App title="Studio profile" className="bg-background">
    <Column key="profile" className="bg-card rounded-xl p-4 gap-2">
      <Text key="label" className="text-foreground font-bold">Display name</Text>
      <Input key="name" bind={name} placeholder="Enter a name"
        className="bg-background text-foreground border-input" />
      <Text key="preview" className="text-muted-foreground">Preview • {name.value}</Text>
      <Button key="clear" onClick={() => name.clear()}
        className="bg-primary text-primary-foreground hover:bg-primary-hover rounded-lg">Clear name</Button>
    </Column>
    <Text key="swatch" className="bg-[#0f766e] text-white rounded-lg">Fixed brand color</Text>
  </App>
);
