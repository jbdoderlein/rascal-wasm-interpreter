// Probe constants only. This module does not define a production interface.
export const CAPACITY = 4096;
export const HEADER_BYTES = 16;
export const EMPTY = 0, DATA = 1, DONE = 2, HTTP = 3, FAILED = 4, CANCELED = 5;
export const STATE = 0, LENGTH = 1, STATUS = 2, CHUNKS = 3;
