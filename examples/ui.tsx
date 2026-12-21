import { App, Row, computed, signal, theme, type NumberSignal } from "@rattlenative/core";
import { Badge, Button, Card, CardDescription, CardTitle, Checkbox, Input, Progress } from "@rattlenative/ui";

const name = signal("Desktop preview");
const tests = signal(1);
const notes = signal(0);
const saved = signal(0);
const checks = computed(() => tests.value + notes.value);

theme({
  canvas: { bg: "#E2E8F0" },
  marker: { bg: "#0F766E" },
  title: { size: 22, weight: "bold", border: "#DBE3ED" },
});

function ReviewStep({ done, title }: { done: NumberSignal; title: string }) {
  return <Checkbox bind={done}>{title}</Checkbox>;
}

export default (
  <App title="Release checklist" className="bg-background text-foreground rounded-3xl p-6 gap-4">
    <Card key="release">
      <Row className="items-center">
        <CardTitle>Release details</CardTitle>
        <Badge variant="secondary" className="w-24">Preview</Badge>
      </Row>
      <CardDescription>Give this build a name for the review.</CardDescription>
      <Row className="gap-2">
        <Input key="name" bind={name} placeholder="Release name" />
        <Button key="clear" variant="outline" className="w-20" onClick={() => name.clear()}>Clear</Button>
      </Row>
    </Card>
    <Card key="review">
      <Row className="items-center">
        <CardTitle>Preflight checks</CardTitle>
        <Badge key="count" className="w-24">{checks.value} of 2</Badge>
      </Row>
      <Progress key="progress" value={checks.value} max={2} />
      <ReviewStep key="tests" done={tests} title="Run the test suite" />
      <ReviewStep key="notes" done={notes} title="Review the release notes" />
      <Row className="gap-2">
        <Button key="reset" variant="secondary" onClick={() => saved.set(0)}>Reset count</Button>
        <Button key="approve" onClick={() => saved.add(1)}>Record review</Button>
      </Row>
      <CardDescription>Reviews recorded for {name.value}   •   {saved.value}</CardDescription>
    </Card>
  </App>
);
