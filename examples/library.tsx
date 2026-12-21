import { App, Button, Checkbox, Column, Input, List, Row, Text, collection, request, signal, theme } from "@rattlenative/core";

const books = collection("Book");
const byTitle = signal(1);
const byPages = signal(2);
const filter = signal("");
const summary = signal("Choose a sort order to load the shelf");
const status = signal("Idle");

theme({
  canvas: { bg: "#E8EDF4" },
  title: { size: 23, weight: "bold", border: "#E2E8F0" },
  marker: { bg: "#0D9488" },
  input: { bg: "#F1F5F9", color: "#0F172A", radius: 10 },
  button: { bg: "#0F766E", hover: "#115E59", color: "#FFFFFF", radius: 10, padding: 10 },
  item: { bg: "#1E293B", color: "#FFFFFF", padding: 12, radius: 12 },
});

export default (
  <App title="Reading shelf" className="bg-white text-slate-900 rounded-3xl p-6 gap-3">
    <Row className="gap-2">
      <Button key="title" onClick={() => request("browse", { order: byTitle }, { books, summary }, status)}>
        Title A–Z
      </Button>
      <Button key="pages" onClick={() => request("browse", { order: byPages }, { books, summary }, status)}>
        Shortest first
      </Button>
    </Row>
    <Input key="filter" bind={filter} placeholder="Filter by title or author" />
    <Column className="bg-teal-50 p-3 rounded-xl gap-1">
      <Text className="text-teal-900 font-semibold">{summary.value}</Text>
      <Text className="text-sm text-teal-800">{books.done} read   •   {books.open} unread   •   {status.value}</Text>
    </Column>
    <List key="shelf" items={books} filter={filter} className="gap-2">
      {book => (
        <Column>
          <Checkbox>{book.title}</Checkbox>
          <Text>{book.author}   •   {book.pages} pages</Text>
        </Column>
      )}
    </List>
  </App>
);
