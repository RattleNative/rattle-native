import { App, Button, Input, Text, signal } from "@rattlenative/core";

const word = signal("");

export default (
  <App title="Mirror">
    <Input key="first" bind={word} placeholder="First" />
    <Input key="second" bind={word} placeholder="Second" />
    <Text>Result • {word.value}</Text>
    <Button key="clear" onClick={() => word.clear()}>Clear</Button>
  </App>
);
