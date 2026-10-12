package dev.osmorelay.app

/** Byte-range arithmetic for resumable uploads, mirroring the server. */
object RangeMath {
    /** Coalesce overlapping or adjacent inclusive [start, end] pairs. */
    fun merge(ranges: List<List<Int>>): List<List<Int>> {
        val out = mutableListOf<List<Int>>()
        for ((start, end) in ranges.sortedBy { it[0] }) {
            val last = out.lastOrNull()
            if (last != null && start <= last[1] + 1) {
                out[out.lastIndex] = listOf(last[0], maxOf(last[1], end))
            } else {
                out.add(listOf(start, end))
            }
        }
        return out
    }

    /** Gaps still needed to cover [0, size). */
    fun missing(ranges: List<List<Int>>, size: Int): List<List<Int>> {
        val out = mutableListOf<List<Int>>()
        var cursor = 0
        for ((start, end) in merge(ranges)) {
            if (start > cursor) out.add(listOf(cursor, start - 1))
            cursor = maxOf(cursor, end + 1)
        }
        if (cursor < size) out.add(listOf(cursor, size - 1))
        return out
    }

    fun covered(ranges: List<List<Int>>): Int =
        merge(ranges).sumOf { it[1] - it[0] + 1 }
}
