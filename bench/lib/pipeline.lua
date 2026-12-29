-- Sends the requests of wrk in groups: each one goes without waiting for the answer to the one before it.
function init(args)
  local requests = {}
  for place = 1, tonumber(args[1]) do
    requests[place] = wrk.format()
  end
  group = table.concat(requests)
end

function request()
  return group
end
