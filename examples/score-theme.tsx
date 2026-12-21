import { App, Row, Column, Text, Value, Button, signal, computed, token, theme, type Action } from "@rattlenative/core";

const home = signal(0);
const away = signal(0);
const total = computed(() => home.value + away.value);

const ink = token("#20243A");
const paper = token("#FFFEF9");
const coral = token("#F8654B");
const cobalt = token("#405ADC");
const space = token(14);
const round = token(16);

theme({
  canvas: { bg: "#E8E9F1" },
  panel: { bg: paper, color: ink, padding: 24, gap: space, radius: 24, maxWidth: 560, font: "Noto Sans" },
  title: { color: ink, size: 23, weight: "bold", border: "#DADBE4" },
  marker: { bg: coral },
  row: { gap: 10 },
  column: { padding: space, gap: 12, radius: round, minWidth: 156 },
  "@home": { bg: "#FFE9DC" },
  "@away": { bg: "#E5EBFF" },
  text: { color: ink, size: 16, weight: "semibold", textAlign: "center" },
  number: { size: 76, weight: "bold", textAlign: "center" },
  "@home.score": { color: "#C33220" },
  "@away.score": { color: cobalt },
  button: { padding: 10, radius: 10, size: 15, bg: paper, color: ink, hover: "#F4F4F2" },
  "@home.actions.add": { bg: coral, color: ink, hover: "#FF8469" },
  "@away.actions.add": { bg: cobalt, color: paper, hover: "#3246AE" },
  "@total": { bg: ink, color: paper, padding: 14, radius: 12 },
});

function Controls({ point, reset }: { point: Action; reset: Action }) {
  return (
    <Row>
      <Button key="add" onClick={point}>+ 1</Button>
      <Button key="reset" onClick={reset}>Reset</Button>
    </Row>
  );
}

function Team({ name, score, point, reset }: {
  name: string; score: number; point: Action; reset: Action;
}) {
  return (
    <Column>
      <Text>{name}</Text>
      <Value key="score" value={score} />
      <Controls key="actions" point={point} reset={reset} />
    </Column>
  );
}

export default (
  <App title="Match score">
    <Row>
      <Team key="home" name="Coral team" score={home.value}
        point={() => home.add(1)} reset={() => home.set(0)} />
      <Team key="away" name="Blue team" score={away.value}
        point={() => away.add(1)} reset={() => away.set(0)} />
    </Row>
    <Text key="total">Total points  •  {total.value}</Text>
  </App>
);
