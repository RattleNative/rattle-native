import { App, Button, Row, Text, Value, computed, effect, signal } from "@rattlenative/core";

const sessions = signal(0);
const minutes = computed(() => sessions.value * 25);
const hours = computed(() => minutes.value / 60);
const rest = computed(() => minutes.value % 60);
effect(hours);

export default (
  <App title="Focus log">
    <Text>Focus minutes</Text>
    <Value value={minutes.value} />
    <Text>{hours.value} h {rest.value} min  •  Sessions logged  {sessions.value}</Text>
    <Row>
      <Button key="log" onClick={() => sessions.add(1)}>+ 25 min</Button>
      <Button key="reset" onClick={() => sessions.set(0)}>Reset</Button>
    </Row>
  </App>
);
