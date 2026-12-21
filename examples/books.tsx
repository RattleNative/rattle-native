import {
  App, Button, Checkbox, Column, Input, List, Row, Text,
  collection, persist, requestInsert, requestRow, signal, theme,
} from "@rattlenative/core";

const books = collection("Reading");
const title = signal("");
const author = signal("");
const filter = signal("");
const status = signal("Ready");

persist(books, "books");

theme({
  canvas: { bg: "#E8EDF4" },
  title: { size: 23, weight: "bold", border: "#E2E8F0" },
  marker: { bg: "#0D9488" },
  input: { bg: "#F1F5F9", color: "#0F172A", radius: 10 },
  button: { bg: "#0F766E", hover: "#115E59", color: "#FFFFFF", radius: 10, padding: 10 },
  item: { bg: "#1E293B", color: "#FFFFFF", padding: 12, radius: 12 },
});

export default (
  <App title="My bookshelf" className="bg-white text-slate-900 rounded-3xl p-6 gap-3">
    <Row className="gap-2">
      <Input key="title" bind={title} placeholder="Title" />
      <Input key="author" bind={author} placeholder="Author" />
      <Button key="add" className="w-24" onClick={() => requestInsert("addBook", { title, author }, books, status)}>Add</Button>
    </Row>
    <Text className="text-sm text-slate-600">To edit a book, fill in the fields to change and click Update.</Text>
    <Input key="filter" bind={filter} placeholder="Filter by title or author" />
    <Column className="rounded-xl bg-teal-50 p-3 gap-1">
      <Text className="text-teal-900 font-semibold">{books.done} read   •   {books.open} unread</Text>
      <Text key="status" className="text-sm text-teal-800">{status.value}</Text>
    </Column>
    <List key="shelf" items={books} filter={filter} className="gap-3">
      {book => (
        <Column>
          <Checkbox>{book.star}  {book.title}</Checkbox>
          <Text>{book.author}</Text>
          <Row>
            <Button onClick={() => requestRow("favorite", book.id, status)}>Toggle star</Button>
            <Button onClick={() => requestRow("editBook", book.id, { title, author }, status)}>Update</Button>
            <Button onClick={book.up}>↑</Button>
            <Button onClick={book.down}>↓</Button>
            <Button onClick={() => requestRow("deleteBook", book.id, status)}>Delete</Button>
          </Row>
        </Column>
      )}
    </List>
  </App>
);
