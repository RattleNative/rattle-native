import { App, Row, Screen, Text, navigate, signal } from "@rattlenative/core";
import { Badge, Button, Card, CardDescription, CardTitle, Input } from "@rattlenative/ui";

const title = signal("");

export default (
  <App title="Studio notes" className="bg-background">
    <Card key="note">
      <Screen name="draft">
        <Row>
          <CardTitle>New note</CardTitle>
          <Badge variant="secondary">Draft</Badge>
        </Row>
        <CardDescription>Give your note a title.</CardDescription>
        <Input key="title" bind={title} placeholder="Note title" />
        <Row>
          <Button key="tips" variant="outline" size="sm" onClick={() => navigate("tips")}>Title tips</Button>
          <Button key="clear" variant="destructive" size="sm" onClick={() => title.clear()}>Clear</Button>
        </Row>
        <Button key="preview" size="lg" onClick={() => navigate("review")}>Preview</Button>
      </Screen>
      <Screen name="tips">
        <Badge>Writing tip</Badge>
        <Text>Start with a short, specific title.</Text>
        <Button key="back" onClick={() => navigate("draft")}>Back</Button>
      </Screen>
      <Screen name="review">
        <Badge variant="outline">Preview</Badge>
        <Text>Title • {title.value}</Text>
        <Button key="edit" variant="secondary" onClick={() => navigate("draft")}>Edit title</Button>
      </Screen>
    </Card>
  </App>
);
