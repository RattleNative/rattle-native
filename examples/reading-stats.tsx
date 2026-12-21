import {
  App, Button, Checkbox, Column, Input, List, Row, Text,
  collection, count, groupBy, request, signal, sum, theme,
} from "@rattlenative/core";

const books = collection("Book");
const order = signal(1);
const filter = signal("");
const summary = signal("Load the sample shelf to start");
const status = signal("Ready");

const titles = count(books, { filter });
const pages = sum(books, "pages", { filter });
const unread = sum(books, "pages", { filter, status: "open" });
const authors = groupBy(books, "author", { filter, sum: "pages" });

theme({
  canvas: { bg: "#E2E8F0" },
  title: { size: 24, weight: "bold", border: "#E2E8F0" },
  marker: { bg: "#0D9488" },
  input: { bg: "#F1F5F9", color: "#0F172A", radius: 10 },
  button: { bg: "#0F766E", hover: "#115E59", color: "#FFFFFF", radius: 10, padding: 10 },
  item: { bg: "#1E293B", color: "#FFFFFF", padding: 12, radius: 10 },
});

export default (
  <App title="Reading progress" className="bg-white text-slate-900 rounded-3xl p-6 gap-3">
    <Row className="gap-2">
      <Input key="filter" bind={filter} placeholder="Find a title or author" />
      <Button key="load" className="w-36" onClick={() => request("browse", { order }, { books, summary }, status)}>
        Load sample
      </Button>
    </Row>
    <Text className="text-sm text-slate-600">{summary.value}   •   {status.value}</Text>
    <Column className="bg-teal-50 rounded-xl p-4 gap-1">
      <Text key="unread" className="text-xl font-bold text-teal-950">{unread.value} pages left</Text>
      <Text key="total" className="text-teal-800">{titles.value} matching titles   •   {pages.value} pages</Text>
    </Column>
    <Text className="font-semibold text-teal-900">By author</Text>
    <List key="authors" items={authors} className="gap-1">
      {author => <Text>{author.key}   •   {author.completed}/{author.count} read   •   {author.sum} pages</Text>}
    </List>
    <Text className="font-semibold text-teal-900">Mark books as read</Text>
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
