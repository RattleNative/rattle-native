import { App, Button, Column, Input, List, Row, Text, signal } from "@rattlenative/core";

const title = signal("");
const books = signal([]);

export default (
  <App title="Reading queue">
    <Row>
      <Input key="title" bind={title} placeholder="Book title" />
      <Button key="add" onClick={() => books.push(title)}>Add book</Button>
    </Row>
    <List key="books" items={books}>
      {book => (
        <Row>
          <Column>
            <Text>{book.text}</Text>
            <Text>Book #{book.id}</Text>
          </Column>
          <Button onClick={book.up}>↑</Button>
          <Button onClick={book.down}>↓</Button>
          <Button onClick={book.remove}>Remove</Button>
        </Row>
      )}
    </List>
  </App>
);
