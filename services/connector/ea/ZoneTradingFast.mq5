//+------------------------------------------------------------------+
//| ZoneTrading fast trade                                            |
//|                                                                  |
//| Sends the trade requests that ZoneTrading Core prepared and      |
//| checked, with OrderSendAsync, so many go out at once instead of  |
//| one blocking request after another. Core decides every request   |
//| (account, symbol, volume, prices, risk checks); this EA adds     |
//| nothing of its own and never trades by itself.                   |
//|                                                                  |
//| Core writes MQL5\Files\ZoneTradingFast\cmd\<name>.txt. A line is |
//| "close=<ticket>", "cancel=<ticket>", or "send|key=value|..." (a  |
//| whole MqlTradeRequest). This EA answers in out\<name>.txt, one   |
//| line per request in order: "<ticket>=<retcode>" for the first    |
//| two, "#<n>=<retcode>|order=..|deal=..|volume=..|price=..|        |
//| comment=.." for a send. Several commands are in flight at once.  |
//+------------------------------------------------------------------+
#property copyright   "ZoneTrading"
#property version     "2.00"
#property description "ZoneTrading fast trade (sends Core's checked requests)"

#define ROOT          "ZoneTradingFast\\"
#define FAST_VERSION  2
#define LOOP_MS       5
#define BEAT_MS       1000
#define ANSWER_MS     8000
#define MOST          400
#define DEVIATION     30

struct Item
  {
   string            batch;
   string            label;
   bool              full;
   uint              request;
   uint              code;
   ulong             order;
   ulong             deal;
   double            volume;
   double            price;
   string            comment;
   bool              done;
   ulong             since;
  };

Item     items[];
ulong    lastBeat = 0;

//+------------------------------------------------------------------+
int OnInit()
  {
   FolderCreate(ROOT + "cmd");
   FolderCreate(ROOT + "out");
   EventSetMillisecondTimer(LOOP_MS);
   Beat();
   return INIT_SUCCEEDED;
  }

//+------------------------------------------------------------------+
void OnDeinit(const int reason)
  {
   EventKillTimer();
   FileDelete(ROOT + "heartbeat.txt");
  }

//+------------------------------------------------------------------+
void Beat()
  {
   lastBeat = GetTickCount64();
   int handle = FileOpen(ROOT + "heartbeat.txt", FILE_WRITE | FILE_TXT | FILE_ANSI);
   if(handle == INVALID_HANDLE)
      return;
   FileWriteString(handle, "version=" + IntegerToString(FAST_VERSION) + "\n");
   FileWriteString(handle, "trade=" + IntegerToString((int)TerminalInfoInteger(TERMINAL_TRADE_ALLOWED)) + "\n");
   FileClose(handle);
  }

//+------------------------------------------------------------------+
ENUM_ORDER_TYPE_FILLING Filling(const string symbol)
  {
   long modes = SymbolInfoInteger(symbol, SYMBOL_FILLING_MODE);
   if((modes & SYMBOL_FILLING_FOK) != 0)
      return ORDER_FILLING_FOK;
   if((modes & SYMBOL_FILLING_IOC) != 0)
      return ORDER_FILLING_IOC;
   return ORDER_FILLING_RETURN;
  }

//+------------------------------------------------------------------+
//| A request Core wrote as "send|key=value|...".                    |
//+------------------------------------------------------------------+
bool Parse(const string line, MqlTradeRequest &ask)
  {
   string parts[];
   int count = StringSplit(line, '|', parts);
   bool symbol = false;
   for(int at = 1; at < count; at++)
     {
      int split = StringFind(parts[at], "=");
      if(split <= 0)
         continue;
      string key = StringSubstr(parts[at], 0, split);
      string value = StringSubstr(parts[at], split + 1);
      if(key == "action")
         ask.action = (ENUM_TRADE_REQUEST_ACTIONS)StringToInteger(value);
      else if(key == "magic")
         ask.magic = (ulong)StringToInteger(value);
      else if(key == "order")
         ask.order = (ulong)StringToInteger(value);
      else if(key == "symbol")
        {
         ask.symbol = value;
         symbol = true;
        }
      else if(key == "volume")
         ask.volume = StringToDouble(value);
      else if(key == "price")
         ask.price = StringToDouble(value);
      else if(key == "stoplimit")
         ask.stoplimit = StringToDouble(value);
      else if(key == "sl")
         ask.sl = StringToDouble(value);
      else if(key == "tp")
         ask.tp = StringToDouble(value);
      else if(key == "deviation")
         ask.deviation = (ulong)StringToInteger(value);
      else if(key == "type")
         ask.type = (ENUM_ORDER_TYPE)StringToInteger(value);
      else if(key == "type_filling")
         ask.type_filling = (ENUM_ORDER_TYPE_FILLING)StringToInteger(value);
      else if(key == "type_time")
         ask.type_time = (ENUM_ORDER_TYPE_TIME)StringToInteger(value);
      else if(key == "expiration")
         ask.expiration = (datetime)StringToInteger(value);
      else if(key == "comment")
         ask.comment = value;
      else if(key == "position")
         ask.position = (ulong)StringToInteger(value);
      else if(key == "position_by")
         ask.position_by = (ulong)StringToInteger(value);
     }
   return ask.action != 0 || symbol;
  }

//+------------------------------------------------------------------+
//| Builds and sends one line's request; false when it never left.   |
//+------------------------------------------------------------------+
bool Send(const string line, Item &item)
  {
   MqlTradeRequest ask;
   MqlTradeResult answer;
   ZeroMemory(ask);
   ZeroMemory(answer);
   item.full = StringFind(line, "send|") == 0;
   if(item.full)
     {
      item.label = "";
      if(!Parse(line, ask))
        {
         item.code = TRADE_RETCODE_INVALID;
         return false;
        }
     }
   else
     {
      int split = StringFind(line, "=");
      string kind = split > 0 ? StringSubstr(line, 0, split) : "";
      ulong ticket = split > 0 ? (ulong)StringToInteger(StringSubstr(line, split + 1)) : 0;
      item.label = IntegerToString((long)ticket);
      if(kind == "close")
        {
         if(!PositionSelectByTicket(ticket))
           {
            item.code = TRADE_RETCODE_POSITION_CLOSED;
            return false;
           }
         string symbol = PositionGetString(POSITION_SYMBOL);
         bool buy = PositionGetInteger(POSITION_TYPE) == POSITION_TYPE_BUY;
         ask.action = TRADE_ACTION_DEAL;
         ask.position = ticket;
         ask.symbol = symbol;
         ask.volume = PositionGetDouble(POSITION_VOLUME);
         ask.type = buy ? ORDER_TYPE_SELL : ORDER_TYPE_BUY;
         ask.price = SymbolInfoDouble(symbol, buy ? SYMBOL_BID : SYMBOL_ASK);
         ask.deviation = DEVIATION;
         ask.type_filling = Filling(symbol);
         ask.comment = "ZoneT close";
        }
      else if(kind == "cancel")
        {
         if(!OrderSelect(ticket))
           {
            item.code = TRADE_RETCODE_INVALID_ORDER;
            return false;
           }
         ask.action = TRADE_ACTION_REMOVE;
         ask.order = ticket;
        }
      else
        {
         item.code = TRADE_RETCODE_INVALID;
         return false;
        }
     }
   if(!OrderSendAsync(ask, answer))
     {
      item.code = answer.retcode == 0 ? TRADE_RETCODE_ERROR : answer.retcode;
      item.comment = answer.comment;
      return false;
     }
   item.request = answer.request_id;
   return true;
  }

//+------------------------------------------------------------------+
//| Takes every waiting command and sends all of its requests.       |
//+------------------------------------------------------------------+
void Take()
  {
   string name;
   long search = FileFindFirst(ROOT + "cmd\\*.txt", name);
   if(search == INVALID_HANDLE)
      return;
   string names[];
   int found = 0;
   do
     {
      ArrayResize(names, found + 1);
      names[found++] = name;
     }
   while(FileFindNext(search, name));
   FileFindClose(search);
   ArraySort(names);
   for(int each = 0; each < found; each++)
     {
      int handle = FileOpen(ROOT + "cmd\\" + names[each], FILE_READ | FILE_TXT | FILE_ANSI);
      if(handle == INVALID_HANDLE)
         continue;
      string lines[];
      int count = 0;
      while(!FileIsEnding(handle) && count < MOST)
        {
         string line = FileReadString(handle);
         if(StringLen(line) == 0)
            continue;
         ArrayResize(lines, count + 1);
         lines[count++] = line;
        }
      FileClose(handle);
      FileDelete(ROOT + "cmd\\" + names[each]);
      string batch = StringSubstr(names[each], 0, StringLen(names[each]) - 4);
      for(int at = 0; at < count; at++)
        {
         int slot = ArraySize(items);
         ArrayResize(items, slot + 1);
         items[slot].batch = batch;
         items[slot].label = "";
         items[slot].full = false;
         items[slot].request = 0;
         items[slot].code = 0;
         items[slot].order = 0;
         items[slot].deal = 0;
         items[slot].volume = 0;
         items[slot].price = 0;
         items[slot].comment = "";
         items[slot].done = false;
         items[slot].since = GetTickCount64();
         if(!Send(lines[at], items[slot]))
            items[slot].done = true;
        }
     }
  }

//+------------------------------------------------------------------+
string Answer(const Item &item, const int index)
  {
   if(!item.full)
      return item.label + "=" + IntegerToString((long)item.code);
   string comment = item.comment;
   StringReplace(comment, "|", " ");
   StringReplace(comment, "\n", " ");
   return "#" + IntegerToString(index) + "=" + IntegerToString((long)item.code)
          + "|order=" + IntegerToString((long)item.order)
          + "|deal=" + IntegerToString((long)item.deal)
          + "|volume=" + DoubleToString(item.volume, 8)
          + "|price=" + DoubleToString(item.price, 10)
          + "|comment=" + comment;
  }

//+------------------------------------------------------------------+
//| Answers each command whose requests all have results (or late).  |
//+------------------------------------------------------------------+
void Answer()
  {
   int total = ArraySize(items);
   if(total == 0)
      return;
   ulong now = GetTickCount64();
   string ready[];
   int readyCount = 0;
   for(int at = 0; at < total; at++)
     {
      string batch = items[at].batch;
      bool seen = false;
      for(int was = 0; was < readyCount; was++)
         if(ready[was] == batch)
            seen = true;
      if(seen)
         continue;
      bool complete = true;
      bool late = false;
      for(int other = 0; other < total; other++)
         if(items[other].batch == batch)
           {
            if(!items[other].done)
               complete = false;
            if(now - items[other].since > ANSWER_MS)
               late = true;
           }
      if(!complete && !late)
         continue;
      string temp = ROOT + "out\\" + batch + ".tmp";
      int handle = FileOpen(temp, FILE_WRITE | FILE_TXT | FILE_ANSI);
      if(handle != INVALID_HANDLE)
        {
         int index = 0;
         for(int other = 0; other < total; other++)
            if(items[other].batch == batch)
               FileWriteString(handle, Answer(items[other], index++) + "\n");
         FileClose(handle);
         FileMove(temp, 0, ROOT + "out\\" + batch + ".txt", FILE_REWRITE);
        }
      ArrayResize(ready, readyCount + 1);
      ready[readyCount++] = batch;
     }
   if(readyCount == 0)
      return;
   // Keep only the requests of commands still waiting.
   int kept = 0;
   for(int at = 0; at < total; at++)
     {
      bool gone = false;
      for(int was = 0; was < readyCount; was++)
         if(ready[was] == items[at].batch)
            gone = true;
      if(!gone)
        {
         if(kept != at)
            items[kept] = items[at];
         kept++;
        }
     }
   ArrayResize(items, kept);
  }

//+------------------------------------------------------------------+
void OnTimer()
  {
   if(GetTickCount64() - lastBeat >= BEAT_MS)
      Beat();
   Take();
   Answer();
  }

//+------------------------------------------------------------------+
void OnTradeTransaction(const MqlTradeTransaction &trans,
                        const MqlTradeRequest &request,
                        const MqlTradeResult &result)
  {
   if(trans.type != TRADE_TRANSACTION_REQUEST)
      return;
   int total = ArraySize(items);
   for(int at = 0; at < total; at++)
      if(!items[at].done && items[at].request == result.request_id)
        {
         items[at].code = result.retcode;
         items[at].order = result.order;
         items[at].deal = result.deal;
         items[at].volume = result.volume;
         items[at].price = result.price;
         items[at].comment = result.comment;
         items[at].done = true;
        }
   Answer();
  }
//+------------------------------------------------------------------+
