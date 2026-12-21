import { App, Row, signal, theme } from "@rattlenative/core";
import { Badge, Card, CardTitle, CardDescription, Dialog, Popover, Select, Tooltip } from "@rattlenative/ui";

const channel = signal(1);
const builds = signal(3);

theme({
  canvas: { bg: "#E2E8F0" },
  marker: { bg: "#0F766E" },
  popup: { bg: "#FFFFFF", border: "#DBE3ED" },
  option: { bg: "#CCFBF1", color: "#115E59" },
  tooltip: { bg: "#0F172A", color: "#FFFFFF" },
  title: { size: 22, weight: "bold", border: "#DBE3ED" },
});

export default (
  <App title="Build queue" className="bg-background text-foreground rounded-3xl p-6 gap-4">
    <Card>
      <CardTitle>Release channel</CardTitle>
      <CardDescription>Choose a destination for the next build.</CardDescription>
      <Row className="gap-2">
        <Select key="channel" bind={channel} options={["Nightly", "Beta", "Stable"]} />
        <Popover key="info" trigger="Channel guide" title="Release channels"
          description="Nightly is for development. Beta is for testers. Stable is for everyone." />
      </Row>
    </Card>
    <Card>
      <Row className="items-center">
        <CardTitle>Local builds</CardTitle>
        <Badge key="count" variant="secondary" className="w-28">{builds.value} queued</Badge>
      </Row>
      <CardDescription>This demo keeps the queue in memory.</CardDescription>
      <Row className="gap-2">
        <Tooltip key="add" trigger="Add build" content="Queue one more local build" onClick={() => builds.add(1)} />
        <Dialog key="reset" trigger="Clear queue" variant="destructive" title="Clear the build queue?"
          description="All queued builds will be removed. This cannot be undone."
          confirm="Clear queue" onConfirm={() => builds.set(0)} />
      </Row>
    </Card>
  </App>
);
