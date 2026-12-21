import { App, Row, Column, Button, Text, Value, type Action, signal, computed, theme } from "@rattlenative/core";

const left = signal(0);
const right = signal(0);
const total = computed(() => left.value + right.value);

theme({
  canvas: { bg: "#EEF2F7" },
  title: { border: "#E2E8F0", size: 22, weight: "bold" },
  marker: { bg: "#7C3AED" },
});

function Team({ name, score, point }: { name: string; score: number; point: Action }) {
  return (
    <Column className="rounded-2xl p-4 gap-3">
      <Text className="text-slate-700 text-center font-semibold">{name}</Text>
      <Value className="text-6xl text-slate-950 text-center font-bold" value={score} />
      <Button key="add" className="bg-court hover:bg-court-hover text-white rounded-xl p-3"
        onClick={point}>+ 1 point</Button>
    </Column>
  );
}

export default (
  <App title="Match score" className="bg-white text-slate-900 max-w-lg rounded-3xl p-6 gap-4">
    <Row className="gap-4">
      <Team key="violet" className="bg-violet-100" name="Violet" score={left.value} point={() => left.add(1)} />
      <Team key="mint" className="bg-teal-100" name="Mint" score={right.value} point={() => right.add(1)} />
    </Row>
    <Text className="bg-slate-100 text-slate-700 font-semibold text-center p-3 rounded-xl">
      Total points  •  {total.value}
    </Text>
  </App>
);
