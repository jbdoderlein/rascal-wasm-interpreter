module DateTimeCases
import Set;
import Exception;
import ValueIO;
bool fields() {
 datetime date=$2024-02-29$;
 datetime stamp=$2024-02-29T12:34:56.789+00:00$;
 return date.year==2024 && date.month==2 && date.day==29 && date.century==20
   && stamp.hour==12 && stamp.minute==34 && stamp.second==56 && stamp.millisecond==789
   && stamp.timezoneOffsetHours==0 && stamp.timezoneOffsetMinutes==0;
}
bool kinds() = $2024-02-29$.isDate && !$2024-02-29$.isTime
   && $2024-02-29T12:34:56.789+00:00$.isDateTime
   && $2024-02-29T12:34:56.789+00:00$.justDate == $2024-02-29$
   && $2024-02-29T12:34:56.789+00:00$.justTime.isTime;
bool offsets() = $2024-02-29T12:00:00.000+02:00$ == $2024-02-29T10:00:00.000+00:00$
 && $2024-02-29T12:00:00.000+02:00$ <= $2024-02-29T10:00:00.000+00:00$
 && $2024-02-29T10:00:00.001+00:00$ > $2024-02-29T12:00:00.000+02:00$;
bool collectionKeys() = size({$2024-02-29T12:00:00.000+02:00$,$2024-02-29T10:00:00.000+00:00$})==2;
bool valueEquality(){ value a=$2024-02-29T12:00:00.000+02:00$; value b=$2024-02-29T10:00:00.000+00:00$; return a==b; }

datetime identity(datetime x)=x;
bool containers() {
 map[str,datetime] dates=("epoch":identity($2000-01-01T00:00:00.000+00:00$));
 return dates["epoch"].year==2000 && [x | datetime x <- [$2024-02-29$]][0] == $2024-02-29$;
}

bool textValues() = readTextValueString(#datetime,"$2024-02-29T12:34:56.789+02:30$") == $2024-02-29T12:34:56.789+02:30$
    && readTextValueString(#datetime,"$T12:34:56.789+02:30$").isTime;

data Snapshot = snapshot(map[str,datetime] stamps);
bool datatypeFields() { Snapshot s=snapshot(("today":$2024-02-29$)); return s.stamps["today"].day==29; }

bool invalidOffsetText(){
 try { readTextValueString(#datetime,"$2024-02-29T12:34:56.000+02:-1$"); }
 catch ParseError(loc _): { return true; }
 return false;
}

bool calendarBoundaries() = $2024-01-01T00:30:00.000+02:00$ == $2023-12-31T22:30:00.000+00:00$
    && $2024-03-01T00:00:00.000+00:00$ > $2024-02-29T23:59:59.999+00:00$;
