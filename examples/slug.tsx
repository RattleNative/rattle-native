import { App, Button, Column, Input, Row, Text, effect, invoke, signal, theme, type Action } from "@rattlenative/core";

const title = signal("Building Native Apps with Rust");
const slug = signal("");
const status = signal("Enter a title and generate a slug.");
effect(status);

theme({
  canvas: { bg: "#E8EDF4" },
  title: { size: 23, weight: "bold", border: "#E2E8F0" },
  marker: { bg: "#0D9488" },
  input: { bg: "#F1F5F9", color: "#0F172A", radius: 10, size: 15 },
  text: { color: "#475569", size: 15 },
});

function Actions({ generate, clear }: { generate: Action; clear: Action }) {
  return (
    <Row className="gap-3">
      <Button key="generate" onClick={generate}
        className="bg-teal-700 hover:bg-teal-800 text-white rounded-xl p-3">Generate slug</Button>
      <Button key="clear" onClick={clear}
        className="bg-slate-100 hover:bg-slate-200 text-slate-800 rounded-xl p-3">Clear title</Button>
    </Row>
  );
}

export default (
  <App title="Slug studio" className="bg-white text-slate-900 rounded-3xl p-6 gap-3">
    <Text className="font-semibold text-slate-900">Page title</Text>
    <Input key="title" bind={title} placeholder="Enter a page title" />
    <Actions key="actions" generate={() => invoke("slugify", title, slug, status)}
      clear={() => title.clear()} />
    <Text key="status" className="text-sm">{status.value}</Text>
    <Column className="bg-teal-50 gap-3 p-4 rounded-2xl">
      <Text className="font-semibold text-teal-900">Editable slug</Text>
      <Input key="slug" bind={slug} placeholder="Your slug" className="bg-white" />
      <Text className="text-teal-800 font-medium">/articles/{slug.value}</Text>
    </Column>
  </App>
);
