import { App, Row, Screen, Text, navigate, signal } from "@rattlenative/core";
import { Badge, Button, Card, CardDescription, CardTitle, Input } from "@rattlenative/ui";

const title = signal("");

export default (
  <App title="Studio layout" className="bg-background">
    <Card key="card" className="min-h-64 justify-between">
      <Row className="items-center gap-2">
        <CardTitle className="text-left">Field notes</CardTitle>
        <Badge key="status" variant="secondary" className="w-fit p-2">Draft</Badge>
      </Row>
      <Screen name="draft">
        <CardDescription className="text-left">Give your note a title.</CardDescription>
        <Row className="items-center gap-2">
          <Input key="title" className="min-w-20" bind={title} placeholder="Note title" />
          <Button key="clear" className="w-20" size="sm" variant="outline"
            onClick={() => title.clear()}>Clear</Button>
        </Row>
        <Row className="justify-end">
          <Button key="preview" className="w-fit" onClick={() => navigate("preview")}>Preview note</Button>
        </Row>
      </Screen>
      <Screen name="preview">
        <Text className="text-left">Title • {title.value}</Text>
        <Row className="justify-end">
          <Button key="edit" className="w-fit min-w-16" variant="secondary" onClick={() => navigate("draft")}>Edit</Button>
        </Row>
      </Screen>
    </Card>
  </App>
);
