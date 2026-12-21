title Reading queue
signal title = ""
signal books = []

row
  key title input title Book title
  key add button push books title Add book
end
key books list books
  row
    column
      bind {item.text}
      bind Book #{item.id}
    end
    button up ↑
    button down ↓
    button remove Remove
  end
end
