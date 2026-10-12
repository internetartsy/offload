package dev.osmorelay.app

import org.junit.Assert.assertEquals
import org.junit.Test

class RangeMathTest {
    @Test fun emptyMeansWholeFileMissing() {
        assertEquals(listOf(listOf(0, 99)), RangeMath.missing(emptyList(), 100))
    }

    @Test fun fullCoverageLeavesNothing() {
        assertEquals(emptyList<List<Int>>(), RangeMath.missing(listOf(listOf(0, 99)), 100))
    }

    @Test fun findsAHoleInTheMiddle() {
        assertEquals(
            listOf(listOf(40, 49)),
            RangeMath.missing(listOf(listOf(0, 39), listOf(50, 99)), 100))
    }

    @Test fun adjacentRangesCoalesce() {
        assertEquals(listOf(listOf(0, 20)), RangeMath.merge(listOf(listOf(0, 10), listOf(11, 20))))
    }

    @Test fun overlappingRangesCoalesce() {
        assertEquals(listOf(listOf(0, 30)), RangeMath.merge(listOf(listOf(0, 20), listOf(10, 30))))
    }

    @Test fun countsCoverageWithoutDoubleCounting() {
        assertEquals(31, RangeMath.covered(listOf(listOf(0, 20), listOf(10, 30))))
    }

    @Test fun emptyFileIsAlreadyComplete() {
        assertEquals(emptyList<List<Int>>(), RangeMath.missing(emptyList(), 0))
    }
}
