import { Button, Input, Row, type Action, type StringSignal } from "@rattlenative/core";

export function Entry({ draft, submit }: { draft: StringSignal; submit: Action }) {
  return (
    <Row className="gap-3">
      <Input key="draft" bind={draft} placeholder="What needs to ship?" className="rounded-xl" />
      <Button key="add" onClick={submit}
        className="bg-amber-400 hover:bg-amber-300 text-slate-950 rounded-xl">Add task</Button>
    </Row>
  );
}
