# Moving a card changes its parent. Its title and action keep their keys.
title Design board
states 2
key board row
  key work column
    text In progress
    at 0 key card column
      key task text App icons
      key toggle button 1 Finish
    end
    at 1 text All clear
  end
  key done column
    text Completed
    at 0 text No items
    at 1 key card column
      key task text App icons
      key toggle button 0 Reopen
    end
  end
end
at 0 text 1 task left
at 1 text All tasks complete
