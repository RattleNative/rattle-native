title My tasks
signal draft = ""
signal query = ""
signal tasks = []
persist tasks todo

row
  key draft input draft What needs doing?
  key add button push tasks draft Add task
end
row
  key search input query Search tasks
  key clear button clear query Clear
end
bind {tasks.open} open   •   {tasks.done} completed
key tasks list tasks query
  row
    checkbox {item.text}
    button up ↑
    button down ↓
    button remove ×
  end
end
